use cot::Template;
use cot::auth::Auth;
use cot::html::Html;
use cot::db::{Auto, Database, Model, ToDbValue, query};
use cot::db::query::{Expr, Query};
use cot::form::{Form, FormResult};
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response, ResponseExt};
use cot::error::NotFound;
use cot::request::extractors::{Path, UrlQuery};
use cot::json::Json;
use std::collections::{BTreeMap, HashMap};
use crate::models::{normalizar_cpf, normalizar_telefone, parse_valor_reais, pode_ir_para, sem_acento, tempo_entre, transicoes_de, Agendamento, Convenio, Medico, Paciente, Pagamento, Prontuario, Receita, Triagem, DURACAO_PADRAO, FORMAS_PAGAMENTO, MODALIDADES_PAGAMENTO, RISCO, STATUS, STATUS_PAGAMENTO};
use super::medico::{prontuario_da_consulta, receitas_da_consulta};

#[derive(Template)]
#[template(path = "recepcao/painel.html")]
struct RecepcaoTemplate {
    hoje: chrono::NaiveDate,
    agenda: Vec<LinhaAgenda>, // agendamentos de hoje, em ordem de horário
    // números dos cartões do topo (≈ .filter(status=...).count())
    total: usize, // sem os cancelados
    confirmados: usize,
    atendidos: usize,
    faltas: usize,
    triagens: HashMap<String, String>, // codigo do agendamento → risco (ou "" se sem classificação)
    pagamentos: HashMap<String, Pagamento>, // codigo do agendamento → cobrança registrada no check-in
    convenios: Vec<Convenio>,      // lista cadastrada em /controle/convenios/ (para o modal de check-in)
    medicos: Vec<Medico>,          // para o <select> do modal "Novo agendamento"
    editando: Option<LinhaAgenda>, // o _campos_agendamento.html pede; aqui sempre None (novo)
    usuario: super::Usuario,
}

// GET /recepcao/  (Agenda do Dia)
pub async fn painel(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    // ≈ .filter(data_hora__date=hoje): de hoje 00:00 até amanhã 00:00 (sem incluir)
    let hoje = chrono::Local::now().date_naive();
    let inicio = hoje.and_time(chrono::NaiveTime::MIN);
    let fim = inicio + chrono::Duration::days(1);
    let do_dia = query!(Agendamento, $data_hora >= inicio && $data_hora < fim).all(&db).await?;

    let pacientes = pacientes_dos_agendamentos(&db, &do_dia).await?;
    let medicos = Medico::objects().all(&db).await?;
    let triagens = triagens_dos_agendamentos(&db, &do_dia).await?;
    let pagamentos = pagamentos_dos_agendamentos(&db, &do_dia).await?;
    let mut convenios = Convenio::objects().all(&db).await?;
    convenios.sort_by_cached_key(|c| sem_acento(&c.nome));
    let agenda = montar_linhas(do_dia, &pacientes, &medicos);

    let conta = |status: &str| agenda.iter().filter(|a| a.status == status).count();
    let (confirmados, atendidos, faltas) = (conta("Confirmado"), conta("Atendido"), conta("Faltou"));
    let total = agenda.len() - conta("Cancelado");

    Html::new(RecepcaoTemplate { hoje, agenda, total, confirmados, atendidos, faltas, triagens, pagamentos, convenios, medicos, editando: None, usuario: u }.render()?).into_response()
}

// GET /recepcao/estado-do-dia/: status das consultas de hoje, em JSON (≈ JsonResponse).
// O JS da Agenda do Dia e do PEP pergunta a cada poucos segundos e, se algo mudou, toca o aviso e redesenha a tela.
// Recepção/Admin recebem todas; o médico, só as dele.
pub async fn estado_do_dia(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    let hoje = chrono::Local::now().date_naive();
    let inicio = hoje.and_time(chrono::NaiveTime::MIN);
    let fim = inicio + chrono::Duration::days(1);
    let do_dia = if u.pode(super::AGENDA) {
        query!(Agendamento, $data_hora >= inicio && $data_hora < fim).all(&db).await?
    } else if u.pode(super::CHAMADOS) {
        // usuário só de Chamados (modo TV): recebe apenas os pacientes solicitados agora
        query!(Agendamento, $data_hora >= inicio && $data_hora < fim && $status == "Solicitado à Recepção").all(&db).await?
    } else if let Some(m) = super::medico_logado(&u, &db).await? {
        let dele = &m; // o query! não aceita &m no meio de um &&
        query!(Agendamento, $medico == dele && $data_hora >= inicio && $data_hora < fim).all(&db).await?
    } else {
        return super::negado(&u);
    };
    let pacientes = pacientes_dos_agendamentos(&db, &do_dia).await?;
    let medicos = Medico::objects().all(&db).await?;
    // { "codigo": { "status": ..., "paciente": ..., "medico": ... } }
    let estado: BTreeMap<String, BTreeMap<&str, String>> = montar_linhas(do_dia, &pacientes, &medicos)
        .into_iter()
        .map(|a| (a.codigo, BTreeMap::from([("status", a.status), ("paciente", a.paciente.nome), ("medico", a.medico.nome)])))
        .collect();
    Json(estado).into_response()
}

#[derive(Template)]
#[template(path = "recepcao/chamados.html")]
struct ChamadosTemplate {
    chamados: Vec<LinhaAgenda>, // "Solicitado à Recepção" de hoje, o mais antigo primeiro (= o próximo)
    usuario: super::Usuario,
}

// GET /recepcao/eventos/ (SSE — Server-Sent Events):
// mantém a conexão aberta e manda "data: atualizar" assim que qualquer consulta muda no servidor,
// substituindo o polling de 5 s. Não trafega dados de paciente no evento; cada aba busca seu estado
// em /recepcao/estado-do-dia/ com as próprias permissões.
pub async fn eventos_agenda(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    let autorizado = u.pode(super::AGENDA)
        || u.pode(super::CHAMADOS)
        || super::medico_logado(&u, &db).await?.is_some();
    if !autorizado {
        return Ok(Response::builder()
            .status(cot::StatusCode::FORBIDDEN)
            .body(cot::Body::empty())
            .expect("resposta 403 válida"));
    }

    let rx = super::ouvir_agenda();
    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        match tokio::time::timeout(std::time::Duration::from_secs(25), rx.recv()).await {
            Ok(Ok(())) | Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => {
                Some((Ok(cot::bytes::Bytes::from_static(b"data: atualizar\n\n")), rx))
            }
            // heartbeat para manter proxies e conexões abertas
            Err(_) => Some((Ok(cot::bytes::Bytes::from_static(b": ping\n\n")), rx)),
            Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => None,
        }
    });

    Ok(Response::builder()
        .status(cot::StatusCode::OK)
        .header(cot::http::header::CONTENT_TYPE, "text/event-stream; charset=utf-8")
        .header(cot::http::header::CACHE_CONTROL, "no-cache, no-store")
        .header("X-Accel-Buffering", "no")
        .header(cot::http::header::CONNECTION, "keep-alive")
        .body(cot::Body::streaming(stream))
        .expect("resposta SSE válida"))
}

// GET /recepcao/chamados/: só os pacientes que o médico pediu (≈ ListView com .filter(status=...))
pub async fn chamados(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CHAMADOS) {
        return super::negado(&u);
    }
    let hoje = chrono::Local::now().date_naive();
    let inicio = hoje.and_time(chrono::NaiveTime::MIN);
    let fim = inicio + chrono::Duration::days(1);
    let do_dia = query!(Agendamento, $data_hora >= inicio && $data_hora < fim && $status == "Solicitado à Recepção").all(&db).await?;
    let pacientes = pacientes_dos_agendamentos(&db, &do_dia).await?;
    let medicos = Medico::objects().all(&db).await?;
    let chamados = montar_linhas(do_dia, &pacientes, &medicos); // já em ordem de horário
    Html::new(ChamadosTemplate { chamados, usuario: u }.render()?).into_response()
}

#[derive(Form)]
pub struct PacienteForm {
    pub nome: String,
    pub nascimento: Option<chrono::NaiveDate>,
    pub telefone: String,
    pub convenio: Option<String>,
    pub email: Option<String>,
    pub cpf: Option<String>,
    pub acao: Option<String>, // "agendar" = após cadastrar, já vai para novo agendamento desse paciente
}

#[derive(Template)]
#[template(path = "recepcao/pacientes.html")]
struct PacientesTemplate {
    pacientes: Vec<Paciente>, // só as linhas da página atual (POR_PAGINA = 50)
    total: usize,
    inicio: usize,
    pagina: usize,
    paginas: usize,
    q: String,
    ordem: String,
    ordens: &'static [(&'static str, &'static str)],
    erro: Option<String>,
    usuario: super::Usuario,
}

const ORDENS_PACIENTES: &[(&str, &str)] = &[
    ("nome:asc", "Nome (A → Z)"),
    ("nome:desc", "Nome (Z → A)"),
    ("recentes:desc", "Mais recentes"),
];

// monta a tela (usada pelo GET e pelo POST com erro)
async fn tela_pacientes(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    tela_pacientes_com_filtro(auth, db, erro, &HashMap::new()).await
}

async fn tela_pacientes_com_filtro(auth: &Auth, db: &Database, erro: Option<String>, params: &HashMap<String, String>) -> cot::Result<Response> {
    let usuario = super::usuario(auth, db).await?;
    let q = params.get("q").map(|v| v.trim().to_string()).unwrap_or_default();
    let ordem = params
        .get("ordem")
        .filter(|o| ORDENS_PACIENTES.iter().any(|(valor, _)| valor == o))
        .cloned()
        .unwrap_or_else(|| ORDENS_PACIENTES[0].0.to_string());

    let (pacientes, total, pagina, paginas, inicio) = if q.is_empty() {
        // caminho rápido: conta no SQL e busca só as 50 linhas da página (sem carregar 20 mil pacientes)
        let total = Query::<Paciente>::new().count(db).await? as usize;
        let paginas = total.div_ceil(POR_PAGINA).max(1);
        let pagina = params.get("pagina").and_then(|p| p.parse::<usize>().ok()).unwrap_or(1).clamp(1, paginas);
        let inicio = (pagina - 1) * POR_PAGINA;
        let order_sql = match ordem.as_str() {
            "nome:desc" => "nome COLLATE NOCASE DESC, id DESC",
            "recentes:desc" => "id DESC",
            _ => "nome COLLATE NOCASE ASC, id ASC",
        };
        let sql = format!("SELECT {COLS_PACIENTE} FROM projeto_piloto__paciente ORDER BY {order_sql} LIMIT ? OFFSET ?");
        let lim = POR_PAGINA as i64;
        let off = inicio as i64;
        let pacientes = db.raw_as_with::<Paciente>(&sql, &[&lim, &off]).await?;
        (pacientes, total, pagina, paginas, inicio)
    } else {
        let mut filtrados = buscar_pacientes_sql(db, &q, None).await?;
        match ordem.as_str() {
            "nome:desc" => {
                filtrados.sort_by_cached_key(|p| sem_acento(&p.nome));
                filtrados.reverse();
            }
            "recentes:desc" => filtrados.sort_by(|a, b| b.id.cmp(&a.id)),
            _ => filtrados.sort_by_cached_key(|p| sem_acento(&p.nome)),
        }
        let total = filtrados.len();
        let paginas = total.div_ceil(POR_PAGINA).max(1);
        let pagina = params.get("pagina").and_then(|p| p.parse::<usize>().ok()).unwrap_or(1).clamp(1, paginas);
        let inicio = (pagina - 1) * POR_PAGINA;
        let pacientes: Vec<Paciente> = filtrados.into_iter().skip(inicio).take(POR_PAGINA).collect();
        (pacientes, total, pagina, paginas, inicio)
    };

    Html::new(PacientesTemplate { pacientes, total, inicio, pagina, paginas, q, ordem, ordens: ORDENS_PACIENTES, erro, usuario }.render()?).into_response()
}

// GET /recepcao/pacientes/
pub async fn pacientes_page(auth: Auth, db: Database, UrlQuery(params): UrlQuery<HashMap<String, String>>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PACIENTES) {
        return super::negado(&u);
    }
    tela_pacientes_com_filtro(&auth, &db, None, &params).await
}

// POST /recepcao/pacientes/
pub async fn pacientes_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<PacienteForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::RECEPCAO) {
        return super::negado(&u);
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_pacientes(&auth, &db, Some("Preencha nome e telefone.".into())).await,
    };

    // ≈ clean_cpf(): padroniza e confere os dígitos; Option + Result → transpose() troca a ordem (Option<Result> → Result<Option>)
    let cpf = match dados.cpf.as_deref().map(normalizar_cpf).transpose() {
        Ok(cpf) => cpf,
        Err(msg) => return tela_pacientes(&auth, &db, Some(msg.into())).await,
    };
    // CPF é unique, então avisa antes de o banco recusar
    if cpf.is_some() && query!(Paciente, $cpf == cpf.clone()).get(&db).await?.is_some() {
        return tela_pacientes(&auth, &db, Some("Já existe um paciente com esse CPF.".into())).await;
    }

    let mut paciente = Paciente {
        id: Auto::auto(),
        codigo: uuid::Uuid::new_v4().to_string(), // ≈ default=uuid.uuid4
        nome: dados.nome,
        nascimento: dados.nascimento,
        telefone: normalizar_telefone(&dados.telefone),
        convenio: dados.convenio,
        email: dados.email,
        cpf,
    };
    paciente.save(&db).await?;

    // ≈ return redirect(...): evita cadastrar de novo se apertar F5
    if dados.acao.as_deref() == Some("agendar") && u.pode(super::AGENDA) {
        return Redirect::new(format!("/recepcao/agendamentos/?paciente={}", paciente.codigo)).into_response();
    }
    Redirect::new("/recepcao/pacientes/").into_response()
}

#[derive(Template)]
#[template(path = "recepcao/paciente_editar.html")]
struct EditarPacienteTemplate {
    paciente: Paciente,
    erro: Option<String>,
    usuario: super::Usuario,
}

pub async fn editar_paciente(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::RECEPCAO) {
        return super::negado(&u);
    }
    let Some(paciente) = query!(Paciente, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Paciente não encontrado").into());
    };
    tela_editar(u, paciente, None)
}

// monta a tela de edição (usada pelo GET e pelo POST com erro)
fn tela_editar(usuario: super::Usuario, paciente: Paciente, erro: Option<String>) -> cot::Result<Response> {
    Html::new(EditarPacienteTemplate { paciente, erro, usuario }.render()?).into_response()
}

// POST /recepcao/pacientes/{codigo}/
pub async fn editar_submit(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<PacienteForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::RECEPCAO) {
        return super::negado(&u);
    }
    let Some(mut paciente) = query!(Paciente, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Paciente não encontrado").into());
    };
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_editar(u, paciente, Some("Preencha nome e telefone.".into())),
    };

    let cpf = match dados.cpf.as_deref().map(normalizar_cpf).transpose() {
        Ok(cpf) => cpf,
        Err(msg) => return tela_editar(u, paciente, Some(msg.into())),
    };
    // ≈ Paciente.objects.filter(cpf=cpf).exclude(pk=paciente.pk).exists()
    if cpf.is_some() && query!(Paciente, $cpf == cpf.clone()).get(&db).await?.is_some_and(|o| o.id != paciente.id) {
        return tela_editar(u, paciente, Some("Já existe outro paciente com esse CPF.".into()));
    }

    paciente.nome = dados.nome;
    paciente.nascimento = dados.nascimento;
    paciente.telefone = normalizar_telefone(&dados.telefone);
    paciente.convenio = dados.convenio;
    paciente.email = dados.email;
    paciente.cpf = cpf;
    paciente.save(&db).await?; // já tem id: atualiza em vez de criar
    super::avisar_agenda();

    // a edição é um modal na ficha: volta para ela
    Redirect::new(format!("/recepcao/pacientes/{}/ficha/", paciente.codigo)).into_response()
}

pub struct ConsultaFicha {
    pub linha: LinhaAgenda,
    pub triagem: Option<Triagem>,
    pub prontuario: Option<Prontuario>, // None = médico não escreveu SOAP
    pub receitas: Vec<Receita>,
    pub pode_imprimir: bool, // só quem gerou a receita (o médico dessa consulta) pode imprimir
}

#[derive(Template)]
#[template(path = "recepcao/paciente_ficha.html")]
struct FichaPacienteTemplate {
    consultas: Vec<ConsultaFicha>, // histórico, mais recente primeiro
    paciente: Paciente,
    usuario: super::Usuario,
}

// GET /recepcao/pacientes/{codigo}/ficha/  (≈ DetailView)
pub async fn ficha_paciente(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PACIENTES) {
        return super::negado(&u);
    }
    let Some(paciente) = query!(Paciente, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Paciente não encontrado").into());
    };
    let medico_logado = super::medico_logado(&u, &db).await?;
    // ≈ Agendamento.objects.filter(paciente=paciente)
    let dele = query!(Agendamento, $paciente == &paciente).all(&db).await?;
    let medicos = Medico::objects().all(&db).await?;
    let mut consultas = montar_linhas(dele, std::slice::from_ref(&paciente), &medicos);
    consultas.reverse(); // ≈ .order_by("-data_hora")
    let mut historico = Vec::new();
    for linha in consultas {
        let triagem = triagem_da_consulta(&db, &linha.codigo).await?;
        let prontuario = prontuario_da_consulta(&db, &linha.codigo).await?;
        let mut receitas = receitas_da_consulta(&db, &linha.codigo).await?;
        receitas.reverse(); // na ordem em que o médico escreveu
        let pode_imprimir = medico_logado.as_ref().is_some_and(|m| m.id == linha.medico.id);
        historico.push(ConsultaFicha { linha, triagem, prontuario, receitas, pode_imprimir });
    }
    Html::new(FichaPacienteTemplate { paciente, consultas: historico, usuario: u }.render()?).into_response()
}

// ================= AGENDAMENTOS =================

// ≈ forms.Form: os campos mandam só o código (UUID) do paciente/médico
#[derive(Form)]
pub struct AgendamentoForm {
    pub paciente: String,
    pub medico: String,
    pub data_hora: chrono::NaiveDateTime, // <input type="datetime-local">
    pub observacao: Option<String>,
    pub voltar: Option<String>, // "/recepcao/" quando veio da Agenda do Dia (editar ou novo pelo modal)
}

// uma linha da agenda já com paciente e médico completos (≈ select_related no Django)
#[derive(Clone)]
pub struct LinhaAgenda {
    pub codigo: String, // para os links e o form de status montarem a URL
    pub data_hora: chrono::NaiveDateTime,
    pub paciente: Paciente,
    pub medico: Medico,
    pub observacao: Option<String>,
    pub status: String,
    pub atendimento_inicio: Option<chrono::NaiveDateTime>,
    pub atendimento_fim: Option<chrono::NaiveDateTime>,
}

impl LinhaAgenda {
    // próximos status permitidos pela máquina de estados
    pub fn proximos_status(&self) -> &'static [&'static str] {
        transicoes_de(&self.status)
    }

    pub fn tempo_atendimento(&self) -> Option<String> {
        tempo_entre(self.atendimento_inicio, self.atendimento_fim)
    }

    // string ISO local para o timer ao vivo no navegador (ex.: "2026-12-21T21:30:05")
    pub fn inicio_iso(&self) -> Option<String> {
        self.atendimento_inicio.map(|d| d.format("%Y-%m-%dT%H:%M:%S").to_string())
    }
}

// Ordem explícita das colunas: o raw_as_with do Cot 0.8 lê por posição (mesma ordem da struct no models.rs)
const COLS_PACIENTE: &str = "id, codigo, nome, nascimento, telefone, convenio, email, cpf";
const COLS_TRIAGEM: &str = "id, codigo, agendamento, queixa, pressao, frequencia, temperatura, saturacao, peso, altura, alergias, medicacoes, risco, atualizado_em";
const COLS_PAGAMENTO: &str = "id, codigo, agendamento, modalidade, convenio, valor_centavos, forma_pagamento, status, pago_em, registrado_por, registrado_em";

// busca apenas os pacientes referenciados pelos agendamentos recebidos (em lotes de 900 para respeitar o limite do SQLite)
pub async fn pacientes_dos_agendamentos(db: &Database, agendamentos: &[Agendamento]) -> cot::Result<Vec<Paciente>> {
    let mut ids: Vec<i64> = agendamentos
        .iter()
        .filter_map(|a| match a.paciente.primary_key() {
            Auto::Fixed(id) => Some(*id),
            Auto::Auto => None,
        })
        .collect();
    ids.sort_unstable();
    ids.dedup();
    let mut resultado = Vec::with_capacity(ids.len());
    for lote in ids.chunks(900) {
        let placeholders = vec!["?"; lote.len()].join(", ");
        let sql = format!("SELECT {COLS_PACIENTE} FROM projeto_piloto__paciente WHERE id IN ({placeholders})");
        let params: Vec<&dyn ToDbValue> = lote.iter().map(|id| id as &dyn ToDbValue).collect();
        resultado.extend(db.raw_as_with::<Paciente>(&sql, &params).await?);
    }
    Ok(resultado)
}

// busca só as triagens das consultas do dia (evita carregar todo o histórico e evita N+1 no painel)
async fn triagens_dos_agendamentos(db: &Database, agendamentos: &[Agendamento]) -> cot::Result<HashMap<String, String>> {
    let mut id_para_codigo = HashMap::with_capacity(agendamentos.len());
    let mut ids = Vec::with_capacity(agendamentos.len());
    for a in agendamentos {
        if let Auto::Fixed(id) = a.id {
            id_para_codigo.insert(id, a.codigo.clone());
            ids.push(id);
        }
    }
    let mut triagens = HashMap::new();
    for lote in ids.chunks(900) {
        let placeholders = vec!["?"; lote.len()].join(", ");
        let sql = format!("SELECT {COLS_TRIAGEM} FROM projeto_piloto__triagem WHERE agendamento IN ({placeholders})");
        let params: Vec<&dyn ToDbValue> = lote.iter().map(|id| id as &dyn ToDbValue).collect();
        for t in db.raw_as_with::<Triagem>(&sql, &params).await? {
            if let Auto::Fixed(ag_id) = t.agendamento.primary_key() {
                if let Some(codigo) = id_para_codigo.get(ag_id) {
                    triagens.insert(codigo.clone(), t.risco.unwrap_or_default());
                }
            }
        }
    }
    Ok(triagens)
}

// busca só os pagamentos das consultas do dia (mesma lógica em lotes de 900)
async fn pagamentos_dos_agendamentos(db: &Database, agendamentos: &[Agendamento]) -> cot::Result<HashMap<String, Pagamento>> {
    let mut id_para_codigo = HashMap::with_capacity(agendamentos.len());
    let mut ids = Vec::with_capacity(agendamentos.len());
    for a in agendamentos {
        if let Auto::Fixed(id) = a.id {
            id_para_codigo.insert(id, a.codigo.clone());
            ids.push(id);
        }
    }
    let mut pagamentos = HashMap::new();
    for lote in ids.chunks(900) {
        let placeholders = vec!["?"; lote.len()].join(", ");
        let sql = format!("SELECT {COLS_PAGAMENTO} FROM projeto_piloto__pagamento WHERE agendamento IN ({placeholders})");
        let params: Vec<&dyn ToDbValue> = lote.iter().map(|id| id as &dyn ToDbValue).collect();
        for p in db.raw_as_with::<Pagamento>(&sql, &params).await? {
            if let Auto::Fixed(ag_id) = p.agendamento.primary_key() {
                if let Some(codigo) = id_para_codigo.get(ag_id) {
                    pagamentos.insert(codigo.clone(), p);
                }
            }
        }
    }
    Ok(pagamentos)
}

// expressão SQLite equivalente a Lower(Unaccent()) — sem coluna extra nem migração
fn sql_sem_acento(coluna: &str) -> String {
    const MAPA: &[(&str, &str)] = &[
        ("Á", "a"), ("À", "a"), ("Â", "a"), ("Ã", "a"), ("Ä", "a"),
        ("á", "a"), ("à", "a"), ("â", "a"), ("ã", "a"), ("ä", "a"),
        ("É", "e"), ("È", "e"), ("Ê", "e"), ("Ë", "e"),
        ("é", "e"), ("è", "e"), ("ê", "e"), ("ë", "e"),
        ("Í", "i"), ("Ì", "i"), ("Î", "i"), ("Ï", "i"),
        ("í", "i"), ("ì", "i"), ("î", "i"), ("ï", "i"),
        ("Ó", "o"), ("Ò", "o"), ("Ô", "o"), ("Õ", "o"), ("Ö", "o"),
        ("ó", "o"), ("ò", "o"), ("ô", "o"), ("õ", "o"), ("ö", "o"),
        ("Ú", "u"), ("Ù", "u"), ("Û", "u"), ("Ü", "u"),
        ("ú", "u"), ("ù", "u"), ("û", "u"), ("ü", "u"),
        ("Ç", "c"), ("ç", "c"),
    ];
    let mut expr = format!("lower({coluna})");
    for (de, para) in MAPA {
        expr = format!("replace({expr}, '{de}', '{para}')");
    }
    expr
}

fn escapar_like(texto: &str) -> String {
    texto.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

// busca pacientes no SQLite ignorando acento em nome/convênio, maiúsculas e pontuação em CPF/telefone
async fn buscar_pacientes_sql(db: &Database, q: &str, limite: Option<i64>) -> cot::Result<Vec<Paciente>> {
    let busca = format!("%{}%", escapar_like(&sem_acento(q)));
    let tel_norm = normalizar_telefone(q);
    let tel_like = format!("%{}%", escapar_like(&tel_norm));
    let cpf_exato = normalizar_cpf(q).ok();
    let digitos: String = q.chars().filter(|c| c.is_ascii_digit()).collect();
    let dig_like = format!("%{digitos}%");
    let tem_letra = q.chars().any(|c| c.is_alphabetic());

    let mut conds = Vec::new();
    let mut params_owned: Vec<String> = Vec::new();
    if let Some(c) = cpf_exato {
        conds.push("cpf = ?".to_string());
        params_owned.push(c);
    }
    if !tel_norm.is_empty() {
        conds.push("telefone LIKE ? ESCAPE '\\'".to_string());
        params_owned.push(tel_like);
    }
    if digitos.len() >= 4 {
        conds.push("replace(replace(coalesce(cpf, ''), '.', ''), '-', '') LIKE ?".to_string());
        params_owned.push(dig_like.clone());
        conds.push("replace(replace(replace(replace(telefone, '(', ''), ')', ''), ' ', ''), '-', '') LIKE ?".to_string());
        params_owned.push(dig_like);
    }
    // só roda os replace() de acento quando há letras na busca (CPF/telefone só com dígitos ficam bem mais rápidos)
    if tem_letra {
        conds.push(format!("{} LIKE ? ESCAPE '\\'", sql_sem_acento("nome")));
        params_owned.push(busca.clone());
        conds.push(format!("{} LIKE ? ESCAPE '\\'", sql_sem_acento("coalesce(convenio, '')")));
        params_owned.push(busca.clone());
        conds.push("lower(coalesce(email, '')) LIKE ? ESCAPE '\\'".to_string());
        params_owned.push(busca);
    } else if conds.is_empty() {
        conds.push("nome LIKE ? ESCAPE '\\'".to_string());
        params_owned.push(busca);
    }

    let mut sql = format!("SELECT {COLS_PACIENTE} FROM projeto_piloto__paciente WHERE {}", conds.join(" OR "));
    // no autocomplete (LIMIT 10), sem ORDER BY o SQLite para assim que acha 10 resultados
    if limite.is_some() {
        sql.push_str(" LIMIT ?");
    }
    let mut params: Vec<&dyn ToDbValue> = params_owned.iter().map(|s| s as &dyn ToDbValue).collect();
    let lim_val;
    if let Some(l) = limite {
        lim_val = l;
        params.push(&lim_val);
    }
    Ok(db.raw_as_with::<Paciente>(&sql, &params).await?)
}

// junta cada agendamento com o paciente e o médico dele, em ordem de horário (busca O(1) via HashMap).
// Usada pela Agenda do Dia (/recepcao/), PEP e pela lista de agendamentos.
pub fn montar_linhas(agendamentos: Vec<Agendamento>, pacientes: &[Paciente], medicos: &[Medico]) -> Vec<LinhaAgenda> {
    let pac_por_id: HashMap<i64, &Paciente> = pacientes
        .iter()
        .filter_map(|p| match p.id {
            Auto::Fixed(id) => Some((id, p)),
            Auto::Auto => None,
        })
        .collect();
    let med_por_id: HashMap<i64, &Medico> = medicos
        .iter()
        .filter_map(|m| match m.id {
            Auto::Fixed(id) => Some((id, m)),
            Auto::Auto => None,
        })
        .collect();
    let mut linhas: Vec<LinhaAgenda> = agendamentos
        .into_iter()
        // filter_map ≈ map + filter: pula a linha se não achar o paciente ou o médico
        .filter_map(|a| {
            let Auto::Fixed(pac_id) = a.paciente.primary_key() else { return None };
            let Auto::Fixed(med_id) = a.medico.primary_key() else { return None };
            let paciente = (*pac_por_id.get(pac_id)?).clone();
            let medico = (*med_por_id.get(med_id)?).clone();
            Some(LinhaAgenda {
                codigo: a.codigo,
                data_hora: a.data_hora,
                paciente,
                medico,
                observacao: a.observacao,
                status: a.status,
                atendimento_inicio: a.atendimento_inicio,
                atendimento_fim: a.atendimento_fim,
            })
        })
        .collect();
    linhas.sort_by_key(|l| l.data_hora); // ≈ .order_by("data_hora")
    linhas
}

#[derive(Template)]
#[template(path = "recepcao/agendamentos.html")]
struct AgendamentosTemplate {
    agendamentos: Vec<LinhaAgenda>, // só as linhas da página atual
    total: usize,                   // quantas passaram nos filtros (todas as páginas)
    inicio: usize,                  // quantas ficaram nas páginas anteriores (para o "51–100 de 312")
    pagina: usize,
    paginas: usize,
    filtro: FiltroAgenda,           // devolve os filtros para os campos continuarem preenchidos
    ordens: &'static [(&'static str, &'static str)],
    medicos: Vec<Medico>,     // para o <select> de médico
    status_opcoes: [&'static str; 9], // as <option> do status (≈ choices)
    editando: Option<LinhaAgenda>,    // usado pelo _campos_agendamento.html; aqui sempre None (novo)
    paciente_pre: Option<Paciente>,   // vindo de ?paciente=<codigo> (atalho "Agendar" / "Cadastrar e agendar")
    erro: Option<String>,
    usuario: super::Usuario,
}

// filtros da lista, vindos da URL: ?q=&de=&status=&ordem=&pagina= (≈ request.GET de um FilterSet do django-filter)
struct FiltroAgenda {
    q: String,
    de: String,     // "A partir de" (AAAA-MM-DD); vazio = todo o histórico
    status: String, // vazio = todos
    ordem: String,  // "campo:asc" ou "campo:desc", um dos valores de ORDENS
}

// as opções do "Ordenar por": (valor que vai na URL, texto da tela). Slice (&[...]) e não array: não precisa contar quantos são
const ORDENS: &[(&str, &str)] = &[
    ("datahora:asc", "Data/hora (mais cedo primeiro)"),
    ("datahora:desc", "Data/hora (mais tarde primeiro)"),
    ("paciente:asc", "Paciente (A → Z)"),
    ("paciente:desc", "Paciente (Z → A)"),
    ("medico:asc", "Médico (A → Z)"),
    ("medico:desc", "Médico (Z → A)"),
    ("status:asc", "Status (A → Z)"),
    ("status:desc", "Status (Z → A)"),
];

const POR_PAGINA: usize = 50;

// monta a tela (usada pelo GET e pelo POST com erro; sem filtros na URL = a partir de hoje)
async fn tela_agendamentos(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    tela_agendamentos_com_paciente(auth, db, erro, None, &HashMap::new()).await
}

async fn tela_agendamentos_com_paciente(auth: &Auth, db: &Database, erro: Option<String>, paciente_pre: Option<Paciente>, params: &HashMap<String, String>) -> cot::Result<Response> {
    let texto = |nome: &str| params.get(nome).map(|v| v.trim().to_string()).unwrap_or_default();
    let filtro = FiltroAgenda {
        q: texto("q"),
        // sem o parâmetro (acabou de abrir a página) = hoje; com ele vazio (a pessoa apagou a data) = todo o histórico
        de: params.get("de").map(|v| v.trim().to_string()).unwrap_or_else(|| chrono::Local::now().date_naive().format("%Y-%m-%d").to_string()),
        status: texto("status"),
        ordem: params.get("ordem").filter(|o| ORDENS.iter().any(|(valor, _)| valor == o)).cloned().unwrap_or_else(|| ORDENS[0].0.to_string()),
    };

    let medicos = Medico::objects().all(db).await?;
    let desde = chrono::NaiveDate::parse_from_str(&filtro.de, "%Y-%m-%d").ok().map(|dia| dia.and_time(chrono::NaiveTime::MIN));
    let pagina_req = params.get("pagina").and_then(|p| p.parse::<usize>().ok()).unwrap_or(1);

    let (agendamentos, total, inicio, pagina, paginas) = if filtro.q.is_empty() && filtro.status.is_empty() && (filtro.ordem == "datahora:asc" || filtro.ordem == "datahora:desc") {
        // caminho rápido: pagina direto no SQLite e carrega só os ≤ 50 pacientes da página
        let mut q_count = Query::<Agendamento>::new();
        let mut q_page = Query::<Agendamento>::new();
        if let Some(d) = desde {
            q_count.filter(Expr::gte(Expr::field("data_hora"), Expr::value(d)));
            q_page.filter(Expr::gte(Expr::field("data_hora"), Expr::value(d)));
        }
        let total = q_count.count(db).await? as usize;
        let paginas = total.div_ceil(POR_PAGINA).max(1);
        let pagina = pagina_req.clamp(1, paginas);
        let inicio = (pagina - 1) * POR_PAGINA;
        let ordem_col = if filtro.ordem == "datahora:desc" {
            Expr::field("data_hora").desc()
        } else {
            Expr::field("data_hora").asc()
        };
        q_page.order_by([ordem_col]).limit(POR_PAGINA as u64).offset(inicio as u64);
        let ags = q_page.all(db).await?;
        let pacientes = pacientes_dos_agendamentos(db, &ags).await?;
        let mut linhas = montar_linhas(ags, &pacientes, &medicos);
        if filtro.ordem == "datahora:desc" {
            linhas.reverse();
        }
        (linhas, total, inicio, pagina, paginas)
    } else {
        // a data filtra no banco (≈ .filter(data_hora__gte=de)); busca e status, em memória, porque o nome está no Paciente/Medico
        let ags = match desde {
            Some(d) => query!(Agendamento, $data_hora >= d).all(db).await?,
            None => Agendamento::objects().all(db).await?,
        };
        let pacientes = pacientes_dos_agendamentos(db, &ags).await?;
        let busca = sem_acento(&filtro.q);
        // shortcut: busca e status filtram em memória todo o período carregado; com dezenas de milhares de agendamentos, filtrar no SQL
        let mut linhas: Vec<LinhaAgenda> = montar_linhas(ags, &pacientes, &medicos)
            .into_iter()
            .filter(|l| filtro.status.is_empty() || l.status == filtro.status)
            .filter(|l| {
                let observacao = l.observacao.as_deref().unwrap_or_default();
                let quando = l.data_hora.format("%d/%m/%Y %H:%M");
                busca.is_empty() || sem_acento(&format!("{} {} {} {} {}", l.paciente.nome, l.medico.nome, observacao, l.status, quando)).contains(&busca)
            })
            .collect();

        // ordena pelo campo escolhido e, no empate, pelo horário (≈ .order_by(campo, "data_hora"))
        let (campo, direcao) = filtro.ordem.split_once(':').unwrap_or(("datahora", "asc"));
        linhas.sort_by_cached_key(|l| {
            let chave = match campo {
                "paciente" => sem_acento(&l.paciente.nome),
                "medico" => sem_acento(&l.medico.nome),
                "status" => l.status.clone(),
                _ => String::new(), // datahora: só o horário decide
            };
            (chave, l.data_hora)
        });
        if direcao == "desc" {
            linhas.reverse();
        }

        // ≈ Paginator(linhas, 50).get_page(pagina): página fora do intervalo vira a primeira/última
        let total = linhas.len();
        let paginas = total.div_ceil(POR_PAGINA).max(1);
        let pagina = pagina_req.clamp(1, paginas);
        let inicio = (pagina - 1) * POR_PAGINA;
        let agendamentos: Vec<LinhaAgenda> = linhas.into_iter().skip(inicio).take(POR_PAGINA).collect();
        (agendamentos, total, inicio, pagina, paginas)
    };

    Html::new(
        AgendamentosTemplate { agendamentos, total, inicio, pagina, paginas, filtro, ordens: ORDENS, medicos, status_opcoes: STATUS, editando: None, paciente_pre, erro, usuario: super::usuario(auth, db).await? }
            .render()?,
    )
    .into_response()
}

// GET /recepcao/agendamentos/
pub async fn agendamentos_page(auth: Auth, db: Database, UrlQuery(params): UrlQuery<HashMap<String, String>>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let paciente_pre = match params.get("paciente") {
        Some(codigo) => query!(Paciente, $codigo == codigo.clone()).get(&db).await?,
        None => None,
    };
    tela_agendamentos_com_paciente(&auth, &db, None, paciente_pre, &params).await
}

// POST /recepcao/agendamentos/
pub async fn agendamentos_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<AgendamentoForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_agendamentos(&auth, &db, Some("Preencha paciente, médico, data e hora.".into())).await,
    };
    // ≈ clean_data_hora(): o calendário já não deixa escolher o passado nem dia sem atendimento, mas a data pode ser digitada
    if dados.data_hora < chrono::Local::now().naive_local() {
        return tela_agendamentos(&auth, &db, Some(NO_PASSADO.into())).await;
    }
    let clinica = super::clinica_atual(&db).await?;
    if !clinica.atende_no_dia(chrono::Datelike::weekday(&dados.data_hora.date())) {
        return tela_agendamentos(&auth, &db, Some(DIA_FECHADO.into())).await;
    }

    // ≈ get_object_or_404, mas mostrando o erro na tela (o id vem do navegador)
    let Some(paciente) = query!(Paciente, $codigo == dados.paciente.clone()).get(&db).await? else {
        return tela_agendamentos(&auth, &db, Some("Paciente não encontrado.".into())).await;
    };
    let Some(medico) = query!(Medico, $codigo == dados.medico.clone()).get(&db).await? else {
        return tela_agendamentos(&auth, &db, Some("Médico não encontrado.".into())).await;
    };

    // usa o tempo de atendimento padrão configurado em Configurações → Clínica
    let duracao = clinica.tempo_atendimento_min();
    if horario_ocupado(&db, &medico.id, dados.data_hora, duracao, None).await? {
        return tela_agendamentos(&auth, &db, Some("Esse médico já tem uma consulta nesse horário (os horários se sobrepõem).".into())).await;
    }

    let mut agendamento = Agendamento {
        id: Auto::auto(),
        codigo: uuid::Uuid::new_v4().to_string(), // ≈ default=uuid.uuid4
        paciente: paciente.into(), // .into() transforma o Paciente em ForeignKey<Paciente>
        medico: medico.into(),
        data_hora: dados.data_hora,
        observacao: dados.observacao,
        status: "Agendado".into(),
        duracao: Some(duracao),
        atendimento_inicio: None,
        atendimento_fim: None,
    };
    agendamento.save(&db).await?;
    super::avisar_agenda();

    // volta para quem abriu o modal (Agenda do Dia ou lista); destino() só aceita caminhos conhecidos
    Redirect::new(destino(dados.voltar.as_deref())).into_response()
}



// ≈ clean(): o mesmo médico não pode ter duas consultas (não canceladas) que se sobreponham.
// A consulta nova vai de `inicio` até `inicio + duracao`. `ignorar` = o próprio agendamento
// (ao editar ou reativar).
async fn horario_ocupado(db: &Database, medico: &Auto<i64>, inicio: chrono::NaiveDateTime, duracao: i32, ignorar: Option<&Auto<i64>>) -> cot::Result<bool> {
    let fim = inicio + chrono::Duration::minutes(duracao.into());
    // busca só os agendamentos de perto (1 dia antes e depois cobre até consultas que passam da meia-noite)
    let de = inicio - chrono::Duration::days(1);
    let ate = fim + chrono::Duration::days(1);
    let ocupado = query!(Agendamento, $data_hora >= de && $data_hora < ate)
        .all(db)
        .await?
        .iter()
        .any(|a| {
            a.medico.primary_key() == medico
                && a.status != "Cancelado"
                && Some(&a.id) != ignorar
                // dois intervalos se cruzam se cada um começa antes do outro terminar
                && a.data_hora < fim
                && inicio < a.fim()
        });
    Ok(ocupado)
}

#[derive(Form)]
pub struct StatusForm {
    pub status: String,
    pub voltar: Option<String>, // "/recepcao/" quando vem da Agenda do Dia
}

// consulta atendida fica como está: não edita nem muda status (regra do dono, 18/12)
const ATENDIDO_FIXO: &str = "Consulta já atendida não pode ser modificada.";

// agendamento não acontece no passado (regra do dono, 20/12)
const NO_PASSADO: &str = "Não dá para agendar no passado: escolha uma data e hora a partir de agora.";
const DIA_FECHADO: &str = "A clínica não atende nesse dia da semana. Ajuste em Configurações → Agenda ou escolha outro dia.";

// POST /recepcao/agendamentos/{codigo}/status/  (cancelar agora é só mudar o status: o histórico fica)
pub async fn mudar_status(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<StatusForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    let Some(mut agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    // quem cuida da agenda muda qualquer status; o médico, só os das consultas dele (pelo PEP)
    let recepcao = u.pode(super::AGENDA);
    if !recepcao && !super::e_medico_da_consulta(&u, &db, &agendamento).await? {
        return super::negado(&u);
    }
    if agendamento.status == "Atendido" {
        if !recepcao {
            return super::negado(&u);
        }
        return tela_agendamentos(&auth, &db, Some(ATENDIDO_FIXO.into())).await;
    }
    // ≈ validar choices: o valor vem do navegador, então só aceita os de STATUS
    let dados = match form {
        FormResult::Ok(dados) if STATUS.contains(&dados.status.as_str()) => dados,
        _ if !recepcao => return super::negado(&u), // o médico não pode ver a tela de agendamentos
        _ => return tela_agendamentos(&auth, &db, Some("Status inválido.".into())).await,
    };
    let status = dados.status;
    // máquina de estados: bloqueia pulos inválidos
    if !pode_ir_para(&agendamento.status, &status) {
        if !recepcao {
            return super::negado(&u);
        }
        let msg = if agendamento.status == "Em triagem" {
            "Paciente em triagem: libere para \"Na recepção\" antes de continuar.".into()
        } else {
            format!("Mudança de status não permitida: {} → {}.", agendamento.status, status)
        };
        return tela_agendamentos(&auth, &db, Some(msg)).await;
    }
    // médico só pode chamar o próximo quando não tiver outro paciente em "Solicitado à Recepção" ou "Em Atendimento"
    if status != agendamento.status && (status == "Solicitado à Recepção" || status == "Em Atendimento") {
        let dia = agendamento.data_hora.date();
        let inicio_dia = dia.and_time(chrono::NaiveTime::MIN);
        let fim_dia = inicio_dia + chrono::Duration::days(1);
        let do_dia = query!(Agendamento, $data_hora >= inicio_dia && $data_hora < fim_dia).all(&db).await?;
        let conflito = do_dia.iter().any(|a| {
            a.id != agendamento.id
                && a.medico.primary_key() == agendamento.medico.primary_key()
                && if status == "Solicitado à Recepção" {
                    a.status == "Solicitado à Recepção" || a.status == "Em Atendimento"
                } else {
                    a.status == "Em Atendimento"
                }
        });
        if conflito {
            if !recepcao {
                return super::negado(&u);
            }
            let msg = if status == "Solicitado à Recepção" {
                "O médico já tem um paciente chamado ou em atendimento. Finalize (status \"Atendido\") antes de chamar o próximo."
            } else {
                "O médico já tem um paciente em atendimento. Finalize (status \"Atendido\") antes de encaminhar outro."
            };
            return tela_agendamentos(&auth, &db, Some(msg.into())).await;
        }
    }
    // reativar um cancelado não pode passar por cima de quem pegou o horário depois
    if agendamento.status == "Cancelado" && status != "Cancelado"
        && horario_ocupado(&db, agendamento.medico.primary_key(), agendamento.data_hora, agendamento.minutos(), Some(&agendamento.id)).await?
    {
        if !recepcao {
            return super::negado(&u);
        }
        return tela_agendamentos(&auth, &db, Some("Esse horário já foi ocupado por outro agendamento.".into())).await;
    }
    let agora = chrono::Local::now().naive_local();
    if status != agendamento.status {
        if status == "Em Atendimento" {
            // inicia o cronômetro quando o paciente entra em atendimento
            agendamento.atendimento_inicio = Some(agora);
            agendamento.atendimento_fim = None;
        } else if status == "Atendido" {
            if agendamento.atendimento_inicio.is_some() && agendamento.atendimento_fim.is_none() {
                agendamento.atendimento_fim = Some(agora);
            }
        } else if agendamento.status == "Em Atendimento" && status == "Na recepção" {
            // voltou para a recepção por engano: zera o cronômetro
            agendamento.atendimento_inicio = None;
            agendamento.atendimento_fim = None;
        }
    }
    agendamento.status = status;
    agendamento.save(&db).await?; // já tem id: atualiza
    super::avisar_agenda();
    Redirect::new(destino(dados.voltar.as_deref())).into_response()
}

// ================= CHECK-IN COM COBRANÇA =================

#[derive(Form)]
pub struct CheckinForm {
    pub modalidade: String,               // "Particular" ou "Convênio"
    pub convenio: Option<String>,         // nome do convênio (quando modalidade = "Convênio")
    pub valor: Option<String>,            // ex.: "250,00" (vazio = 0,00 em Convênio)
    pub status_pagamento: String,         // "Pago" ou "Pendente"
    pub forma_pagamento: Option<String>,  // Pix, Cartão de Crédito, Cartão de Débito, Dinheiro
    pub voltar: Option<String>,
}

// POST /recepcao/agendamentos/{codigo}/checkin/
// Grava (ou atualiza) a cobrança da consulta no model Pagamento e muda o status para "Na recepção".
pub async fn checkin_submit(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<CheckinForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let Some(mut agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    if agendamento.status == "Atendido" {
        return tela_agendamentos(&auth, &db, Some(ATENDIDO_FIXO.into())).await;
    }
    if !pode_ir_para(&agendamento.status, "Na recepção") {
        return tela_agendamentos(&auth, &db, Some(format!("Check-in não permitido a partir de \"{}\".", agendamento.status))).await;
    }
    let FormResult::Ok(dados) = form else {
        return tela_agendamentos(&auth, &db, Some("Dados inválidos no check-in.".into())).await;
    };
    if !MODALIDADES_PAGAMENTO.contains(&dados.modalidade.as_str()) {
        return tela_agendamentos(&auth, &db, Some("Modalidade de cobrança inválida.".into())).await;
    }
    if !STATUS_PAGAMENTO.contains(&dados.status_pagamento.as_str()) {
        return tela_agendamentos(&auth, &db, Some("Situação de pagamento inválida.".into())).await;
    }
    let convenio = if dados.modalidade == "Convênio" {
        let nome = dados.convenio.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if nome.is_none() {
            return tela_agendamentos(&auth, &db, Some("Informe o convênio para o check-in.".into())).await;
        }
        nome
    } else {
        None
    };
    let valor_centavos = match dados
        .valor
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_valor_reais)
        .transpose()
    {
        Ok(Some(v)) => v,
        Ok(None) => 0,
        Err(msg) => return tela_agendamentos(&auth, &db, Some(msg.into())).await,
    };
    let forma_pagamento = if dados.status_pagamento == "Pago" && valor_centavos > 0 {
        match dados.forma_pagamento.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(f) if FORMAS_PAGAMENTO.contains(&f) => Some(f.to_string()),
            Some(_) => return tela_agendamentos(&auth, &db, Some("Forma de pagamento inválida.".into())).await,
            None => return tela_agendamentos(&auth, &db, Some("Escolha a forma de pagamento.".into())).await,
        }
    } else if dados.modalidade == "Convênio" {
        Some("Convênio".into())
    } else {
        dados
            .forma_pagamento
            .as_deref()
            .map(str::trim)
            .filter(|f| FORMAS_PAGAMENTO.contains(f))
            .map(str::to_string)
    };

    let agora = chrono::Local::now().naive_local();
    let pago_em = (dados.status_pagamento == "Pago").then_some(agora);
    let da_consulta = &agendamento;
    let mut pagamento = match query!(Pagamento, $agendamento == da_consulta).get(&db).await? {
        Some(p) => p,
        None => Pagamento {
            id: Auto::auto(),
            codigo: uuid::Uuid::new_v4().to_string(),
            agendamento: agendamento.clone().into(),
            modalidade: String::new(),
            convenio: None,
            valor_centavos: 0,
            forma_pagamento: None,
            status: String::new(),
            pago_em: None,
            registrado_por: String::new(),
            registrado_em: agora,
        },
    };
    pagamento.modalidade = dados.modalidade;
    pagamento.convenio = convenio;
    pagamento.valor_centavos = valor_centavos;
    pagamento.forma_pagamento = forma_pagamento;
    pagamento.status = dados.status_pagamento;
    pagamento.pago_em = pago_em;
    pagamento.registrado_por = u.nome;
    pagamento.registrado_em = agora;
    pagamento.save(&db).await?;

    agendamento.status = "Na recepção".into();
    agendamento.save(&db).await?;
    super::avisar_agenda();
    Redirect::new(destino(dados.voltar.as_deref())).into_response()
}

// ================= EDITAR AGENDAMENTO =================

#[derive(Template)]
#[template(path = "recepcao/agendamento_editar.html")]
struct EditarAgendamentoTemplate {
    editando: Option<LinhaAgenda>, // sempre Some aqui; é Option para o include servir às duas telas
    medicos: Vec<Medico>,
    erro: Option<String>,
    usuario: super::Usuario,
}

// monta a tela de edição (usada pelo GET e pelo POST com erro)
async fn tela_editar_agendamento(auth: &Auth, db: &Database, agendamento: Agendamento, erro: Option<String>) -> cot::Result<Response> {
    let pacientes = pacientes_dos_agendamentos(db, std::slice::from_ref(&agendamento)).await?;
    let medicos = Medico::objects().all(db).await?;
    let editando = montar_linhas(vec![agendamento], &pacientes, &medicos).pop(); // a única linha
    Html::new(EditarAgendamentoTemplate { editando, medicos, erro, usuario: super::usuario(auth, db).await? }.render()?).into_response()
}

// GET /recepcao/agendamentos/{codigo}/
pub async fn editar_agendamento(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    if agendamento.status == "Atendido" {
        return tela_agendamentos(&auth, &db, Some(ATENDIDO_FIXO.into())).await;
    }
    tela_editar_agendamento(&auth, &db, agendamento, None).await
}

// POST /recepcao/agendamentos/{codigo}/
pub async fn editar_agendamento_submit(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<AgendamentoForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let Some(mut agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    if agendamento.status == "Atendido" {
        return tela_agendamentos(&auth, &db, Some(ATENDIDO_FIXO.into())).await;
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_editar_agendamento(&auth, &db, agendamento, Some("Preencha paciente, médico, data e hora.".into())).await,
    };
    // só barra se a data mudou: corrigir a observação de uma consulta antiga (que já está no passado) continua valendo
    if dados.data_hora != agendamento.data_hora && dados.data_hora < chrono::Local::now().naive_local() {
        return tela_editar_agendamento(&auth, &db, agendamento, Some(NO_PASSADO.into())).await;
    }
    if dados.data_hora.date() != agendamento.data_hora.date() {
        let clinica = super::clinica_atual(&db).await?;
        if !clinica.atende_no_dia(chrono::Datelike::weekday(&dados.data_hora.date())) {
            return tela_editar_agendamento(&auth, &db, agendamento, Some(DIA_FECHADO.into())).await;
        }
    }
    let Some(paciente) = query!(Paciente, $codigo == dados.paciente.clone()).get(&db).await? else {
        return tela_editar_agendamento(&auth, &db, agendamento, Some("Paciente não encontrado.".into())).await;
    };
    let Some(medico) = query!(Medico, $codigo == dados.medico.clone()).get(&db).await? else {
        return tela_editar_agendamento(&auth, &db, agendamento, Some("Médico não encontrado.".into())).await;
    };
    // ≈ clean(): mesmo conflito do cadastro, ignorando o próprio agendamento.
    // Um cancelado não ocupa horário, então pode ser movido para qualquer lugar.
    // a duração não muda na edição: usa a que o agendamento já tem (antigos podem ter outra)
    if agendamento.status != "Cancelado" && horario_ocupado(&db, &medico.id, dados.data_hora, agendamento.minutos(), Some(&agendamento.id)).await? {
        return tela_editar_agendamento(&auth, &db, agendamento, Some("Esse médico já tem uma consulta nesse horário (os horários se sobrepõem).".into())).await;
    }

    agendamento.paciente = paciente.into();
    agendamento.medico = medico.into();
    agendamento.data_hora = dados.data_hora;
    agendamento.observacao = dados.observacao;
    agendamento.save(&db).await?; // já tem id: atualiza (o status não muda aqui)
    super::avisar_agenda();

    Redirect::new(destino(dados.voltar.as_deref())).into_response()
}



fn destino(voltar: Option<&str>) -> &str {
    match voltar {
        Some(v) if v == "/recepcao/" || v == "/recepcao/chamados/" || v.starts_with("/medico/") => v,
        _ => "/recepcao/agendamentos/",
    }
}
// GET /recepcao/buscar-pacientes/?q=texto  → até 10 pacientes em JSON (autocomplete do agendamento)
// ≈ Paciente.objects.filter(Q(nome__icontains=q) | Q(telefone__icontains=q) | Q(cpf=q))[:10] + JsonResponse
pub async fn buscar_pacientes(auth: Auth, db: Database, UrlQuery(params): UrlQuery<HashMap<String, String>>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let q = params.get("q").map(|t| t.trim().to_string()).unwrap_or_default();
    if q.chars().count() < 2 {
        return Json(Vec::<BTreeMap<&str, String>>::new()).into_response();
    }
    // BTreeMap (≈ dict) já sabe virar JSON: não precisa de #[derive(Serialize)] nem do crate serde
    // Usa sql_sem_acento no SQLite para "joao" encontrar "João" (o icontains do Cot não ignora acento)
    let pacientes: Vec<BTreeMap<&str, String>> = buscar_pacientes_sql(&db, &q, Some(10))
        .await?
        .into_iter()
        .map(|p| {
            BTreeMap::from([
                ("codigo", p.codigo), // nunca o id
                ("nome", p.nome),
                ("telefone", p.telefone),
                ("cpf", p.cpf.unwrap_or_default()),
                ("nascimento", p.nascimento.map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_default()),
                ("convenio", p.convenio.unwrap_or_default()),
                ("email", p.email.unwrap_or_default()),
            ])
        })
        .collect();
    Json(pacientes).into_response()
}

// GET /recepcao/agenda-medico/?medico={codigo}&mes=2026-12: horários já ocupados do médico naquele mês, para o
// calendário do modal "Novo agendamento". Só início e fim: o nome do paciente não precisa sair do servidor.
pub async fn agenda_medico(auth: Auth, db: Database, UrlQuery(params): UrlQuery<HashMap<String, String>>) -> cot::Result<Response> {
    use chrono::Datelike; // traz o .with_day() para as datas (em Rust o método só existe com o trait importado)
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let codigo = params.get("medico").cloned().unwrap_or_default();
    let Some(medico) = query!(Medico, $codigo == codigo).get(&db).await? else {
        return Json(Vec::<BTreeMap<&str, String>>::new()).into_response(); // médico que não existe: nada ocupado
    };
    // "2026-12" vira o dia 1º do mês; vazio ou inválido = mês atual
    let primeiro = params
        .get("mes")
        .and_then(|m| chrono::NaiveDate::parse_from_str(&format!("{m}-01"), "%Y-%m-%d").ok())
        .unwrap_or_else(|| chrono::Local::now().date_naive().with_day(1).unwrap());
    let inicio = primeiro.and_time(chrono::NaiveTime::MIN);
    let fim = inicio + chrono::Months::new(1); // ≈ relativedelta(months=1)
    let dele = &medico; // o query! não aceita &medico no meio de um &&
    let ocupados: Vec<BTreeMap<&str, String>> = query!(Agendamento, $medico == dele && $data_hora >= inicio && $data_hora < fim)
        .all(&db)
        .await?
        .into_iter()
        .filter(|a| a.status != "Cancelado") // cancelado libera o horário (igual ao horario_ocupado)
        .map(|a| {
            BTreeMap::from([
                ("inicio", a.data_hora.format("%Y-%m-%dT%H:%M").to_string()),
                ("fim", a.fim().format("%Y-%m-%dT%H:%M").to_string()),
            ])
        })
        .collect();
    Json(ocupados).into_response()
}

// GET /recepcao/agenda-semana/?inicio=2026-12-20&fim=2026-12-27: consultas do período (padrão: dom → sáb da semana).
// Serve as visões Dia, Semana e Mês (limitado a 45 dias por chamada). Usa pacientes_dos_agendamentos() e retorna 403 sem permissão.
pub async fn agenda_semana(auth: Auth, db: Database, UrlQuery(params): UrlQuery<HashMap<String, String>>) -> cot::Result<Response> {
    use chrono::Datelike;
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::AGENDA) {
        return Ok(Response::builder()
            .status(cot::StatusCode::FORBIDDEN)
            .body(cot::Body::empty())
            .expect("resposta 403 válida"));
    }
    let hoje = chrono::Local::now().date_naive();
    let (data_ini, data_fim) = match (
        params.get("inicio").and_then(|d| chrono::NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok()),
        params.get("fim").and_then(|d| chrono::NaiveDate::parse_from_str(d.trim(), "%Y-%m-%d").ok()),
    ) {
        (Some(i), Some(f)) if f > i => (i, f.min(i + chrono::Duration::days(45))),
        (Some(i), _) => {
            let dom = i - chrono::Duration::days(i.weekday().num_days_from_sunday() as i64);
            (dom, dom + chrono::Duration::days(7))
        }
        _ => {
            let dom = hoje - chrono::Duration::days(hoje.weekday().num_days_from_sunday() as i64);
            (dom, dom + chrono::Duration::days(7))
        }
    };
    let inicio = data_ini.and_time(chrono::NaiveTime::MIN);
    let fim = data_fim.and_time(chrono::NaiveTime::MIN);

    let ags = query!(Agendamento, $data_hora >= inicio && $data_hora < fim).all(&db).await?;
    let ags: Vec<Agendamento> = ags.into_iter().filter(|a| a.status != "Cancelado").collect();
    let duracoes: HashMap<String, i32> = ags.iter().map(|a| (a.codigo.clone(), a.minutos())).collect();
    let pacientes = pacientes_dos_agendamentos(&db, &ags).await?;
    let medicos = Medico::objects().all(&db).await?;
    let itens: Vec<BTreeMap<&str, String>> = montar_linhas(ags, &pacientes, &medicos)
        .into_iter()
        .map(|a| {
            let dur = duracoes.get(&a.codigo).copied().unwrap_or(DURACAO_PADRAO);
            BTreeMap::from([
                ("codigo", a.codigo),
                ("data", a.data_hora.format("%Y-%m-%d").to_string()),
                ("hora", a.data_hora.format("%H:%M").to_string()),
                ("duracao", dur.to_string()),
                ("paciente", a.paciente.nome.clone()),
                ("paciente_codigo", a.paciente.codigo.clone()),
                ("paciente_tel", a.paciente.telefone.clone()),
                ("paciente_idade", a.paciente.idade().unwrap_or_default()),
                ("paciente_convenio", a.paciente.convenio.clone().unwrap_or_default()),
                ("medico", a.medico.nome.clone()),
                ("medico_codigo", a.medico.codigo.clone()),
                ("medico_crm", a.medico.crm.clone()),
                ("especialidade", a.medico.especialidade.clone()),
                ("valor_consulta", a.medico.valor_consulta_input()),
                ("observacao", a.observacao.unwrap_or_default()),
                ("status", a.status),
            ])
        })
        .collect();

    let mut resp = Json(itens).into_response()?;
    resp.headers_mut().insert(
        cot::http::header::CACHE_CONTROL,
        cot::http::HeaderValue::from_static("no-store"),
    );
    Ok(resp)
}

// ================= TRIAGEM =================

// ≈ Triagem.objects.filter(agendamento__codigo=codigo).first()
pub async fn triagem_da_consulta(db: &Database, codigo: &str) -> cot::Result<Option<Triagem>> {
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(db).await? else {
        return Ok(None);
    };
    let da_consulta = &agendamento;
    Ok(query!(Triagem, $agendamento == da_consulta).get(db).await?)
}

#[derive(Form)]
pub struct TriagemForm {
    // todos os campos são opcionais (vazio chega como None)
    queixa: Option<String>,
    pressao: Option<String>,
    frequencia: Option<String>,
    temperatura: Option<String>,
    saturacao: Option<String>,
    peso: Option<String>,
    altura: Option<String>,
    alergias: Option<String>,
    medicacoes: Option<String>,
    risco: Option<String>,
    acao: Option<String>, // "triagem" mantém em triagem; "liberar" coloca em "Na recepção"
}

#[derive(Template)]
#[template(path = "recepcao/triagem.html")]
struct TriagemTemplate {
    consulta: LinhaAgenda,
    triagem: Option<Triagem>,
    risco_opcoes: [&'static str; 3],
    erro: Option<String>,
    usuario: super::Usuario,
}

async fn tela_triagem(auth: &Auth, db: &Database, codigo: &str, erro: Option<String>) -> cot::Result<Response> {
    let u = super::usuario(auth, db).await?;
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    if agendamento.status == "Atendido" {
        return Redirect::new("/recepcao/").into_response();
    }
    let triagem = triagem_da_consulta(db, codigo).await?;
    let pacientes = pacientes_dos_agendamentos(db, std::slice::from_ref(&agendamento)).await?;
    let medicos = Medico::objects().all(db).await?;
    let Some(consulta) = montar_linhas(vec![agendamento], &pacientes, &medicos).pop() else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    Html::new(TriagemTemplate { consulta, triagem, risco_opcoes: RISCO, erro, usuario: u }.render()?).into_response()
}

// GET /recepcao/agendamentos/{codigo}/triagem/
pub async fn triagem_page(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::RECEPCAO) {
        return super::negado(&u);
    }
    tela_triagem(&auth, &db, &codigo, None).await
}

// POST /recepcao/agendamentos/{codigo}/triagem/  (≈ update_or_create)
pub async fn triagem_submit(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<TriagemForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::RECEPCAO) {
        return super::negado(&u);
    }
    let Some(mut agendamento) = query!(Agendamento, $codigo == codigo.clone()).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    if agendamento.status == "Atendido" {
        return Redirect::new("/recepcao/").into_response();
    }
    let FormResult::Ok(dados) = form else {
        return tela_triagem(&auth, &db, &codigo, Some("Não foi possível ler os dados da triagem.".into())).await;
    };
    if let Some(r) = &dados.risco {
        if !RISCO.contains(&r.as_str()) {
            return tela_triagem(&auth, &db, &codigo, Some("Classificação de risco inválida.".into())).await;
        }
    }
    let em_consulta = agendamento.status == "Solicitado à Recepção" || agendamento.status == "Em Atendimento";
    let novo_status = match dados.acao.as_deref() {
        Some("triagem") if !em_consulta && pode_ir_para(&agendamento.status, "Em triagem") => Some("Em triagem"),
        Some("liberar") if !em_consulta && pode_ir_para(&agendamento.status, "Na recepção") => Some("Na recepção"),
        _ => None, // "manter" ou já em consulta: só salva os dados opcionais da triagem sem mudar o status
    };
    if let Some(s) = novo_status {
        agendamento.status = s.into();
        agendamento.save(&db).await?;
    }
    let da_consulta = &agendamento;
    let mut triagem = match query!(Triagem, $agendamento == da_consulta).get(&db).await? {
        Some(t) => t,
        None => Triagem {
            id: Auto::auto(),
            codigo: uuid::Uuid::new_v4().to_string(),
            agendamento: agendamento.into(),
            queixa: None,
            pressao: None,
            frequencia: None,
            temperatura: None,
            saturacao: None,
            peso: None,
            altura: None,
            alergias: None,
            medicacoes: None,
            risco: None,
            atualizado_em: chrono::Local::now().naive_local(),
        },
    };
    triagem.queixa = dados.queixa;
    triagem.pressao = dados.pressao;
    triagem.frequencia = dados.frequencia;
    triagem.temperatura = dados.temperatura;
    triagem.saturacao = dados.saturacao;
    triagem.peso = dados.peso;
    triagem.altura = dados.altura;
    triagem.alergias = dados.alergias;
    triagem.medicacoes = dados.medicacoes;
    triagem.risco = dados.risco;
    triagem.atualizado_em = chrono::Local::now().naive_local();
    triagem.save(&db).await?;
    super::avisar_agenda();

    Redirect::new("/recepcao/").into_response()
}
