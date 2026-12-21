use cot::Template;
use cot::auth::Auth;
use cot::html::Html;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use cot::error::NotFound;
use cot::request::extractors::{Path, UrlQuery};
use cot::json::Json;
use std::collections::{BTreeMap, HashMap};
use crate::models::{normalizar_cpf, normalizar_telefone, pode_ir_para, sem_acento, transicoes_de, Agendamento, Medico, Paciente, Prontuario, Receita, Triagem, DURACAO_PADRAO, RISCO, STATUS};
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

    let pacientes = Paciente::objects().all(&db).await?;
    let medicos = Medico::objects().all(&db).await?;
    let agenda = montar_linhas(do_dia, &pacientes, &medicos);
    let todas_triagens = Triagem::objects().all(&db).await?;
    let mut triagens = HashMap::new();
    for a in &agenda {
        if let Some(ag) = query!(Agendamento, $codigo == a.codigo.clone()).get(&db).await? {
            if let Some(t) = todas_triagens.iter().find(|t| t.agendamento.primary_key() == &ag.id) {
                triagens.insert(a.codigo.clone(), t.risco.clone().unwrap_or_default());
            }
        }
    }

    let conta = |status: &str| agenda.iter().filter(|a| a.status == status).count();
    let (confirmados, atendidos, faltas) = (conta("Confirmado"), conta("Atendido"), conta("Faltou"));
    let total = agenda.len() - conta("Cancelado");

    Html::new(RecepcaoTemplate { hoje, agenda, total, confirmados, atendidos, faltas, triagens, medicos, editando: None, usuario: u }.render()?).into_response()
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
    let pacientes = Paciente::objects().all(&db).await?;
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

// GET /recepcao/chamados/: só os pacientes que o médico pediu (≈ ListView com .filter(status=...))
pub async fn chamados(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CHAMADOS) {
        return super::negado(&u);
    }
    let hoje = chrono::Local::now().date_naive();
    let inicio = hoje.and_time(chrono::NaiveTime::MIN);
    let fim = inicio + chrono::Duration::days(1);
    let do_dia = query!(Agendamento, $data_hora >= inicio && $data_hora < fim).all(&db).await?;
    let pacientes = Paciente::objects().all(&db).await?;
    let medicos = Medico::objects().all(&db).await?;
    let mut chamados = montar_linhas(do_dia, &pacientes, &medicos); // já em ordem de horário
    chamados.retain(|a| a.status == "Solicitado à Recepção");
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
    pacientes: Vec<Paciente>,
    erro: Option<String>,
    usuario: super::Usuario,
}

// monta a tela (usada pelo GET e pelo POST com erro)
async fn tela_pacientes(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let usuario = super::usuario(auth, db).await?;
    let pacientes = Paciente::objects().all(db).await?; // médico também vê todos
    Html::new(PacientesTemplate { pacientes, erro, usuario }.render()?).into_response()
}

// GET /recepcao/pacientes/
pub async fn pacientes_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PACIENTES) {
        return super::negado(&u);
    }
    tela_pacientes(&auth, &db, None).await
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
}

impl LinhaAgenda {
    // próximos status permitidos pela máquina de estados (para o <select> de /recepcao/agendamentos/)
    pub fn proximos_status(&self) -> &'static [&'static str] {
        transicoes_de(&self.status)
    }
}

// junta cada agendamento com o paciente e o médico dele, em ordem de horário.
// Usada pela Agenda do Dia (/recepcao/) e pela lista de agendamentos.
// ponytail: recebe todos os pacientes/médicos; com milhares, buscar só os ids usados
pub fn montar_linhas(agendamentos: Vec<Agendamento>, pacientes: &[Paciente], medicos: &[Medico]) -> Vec<LinhaAgenda> {
    let mut linhas: Vec<LinhaAgenda> = agendamentos
        .into_iter()
        // filter_map ≈ map + filter: pula a linha se não achar o paciente ou o médico
        .filter_map(|a| {
            let paciente = pacientes.iter().find(|p| &p.id == a.paciente.primary_key())?.clone();
            let medico = medicos.iter().find(|m| &m.id == a.medico.primary_key())?.clone();
            Some(LinhaAgenda { codigo: a.codigo, data_hora: a.data_hora, paciente, medico, observacao: a.observacao, status: a.status })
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

    // a data filtra no banco (≈ .filter(data_hora__gte=de)); busca e status, em memória, porque o nome está no Paciente/Medico
    let agendamentos = match chrono::NaiveDate::parse_from_str(&filtro.de, "%Y-%m-%d") {
        Ok(dia) => {
            let desde = dia.and_time(chrono::NaiveTime::MIN);
            query!(Agendamento, $data_hora >= desde).all(db).await?
        }
        Err(_) => Agendamento::objects().all(db).await?,
    };
    let pacientes = Paciente::objects().all(db).await?;
    let medicos = Medico::objects().all(db).await?;
    let busca = sem_acento(&filtro.q);
    // shortcut: busca e status filtram em memória todo o período carregado; com dezenas de milhares de agendamentos, filtrar no SQL
    let mut linhas: Vec<LinhaAgenda> = montar_linhas(agendamentos, &pacientes, &medicos)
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
    let pagina = params.get("pagina").and_then(|p| p.parse::<usize>().ok()).unwrap_or(1).clamp(1, paginas);
    let inicio = (pagina - 1) * POR_PAGINA;
    let agendamentos: Vec<LinhaAgenda> = linhas.into_iter().skip(inicio).take(POR_PAGINA).collect();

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
    // ≈ clean_data_hora(): o calendário já não deixa escolher o passado, mas a data pode ser digitada no campo
    if dados.data_hora < chrono::Local::now().naive_local() {
        return tela_agendamentos(&auth, &db, Some(NO_PASSADO.into())).await;
    }

    // ≈ get_object_or_404, mas mostrando o erro na tela (o id vem do navegador)
    let Some(paciente) = query!(Paciente, $codigo == dados.paciente.clone()).get(&db).await? else {
        return tela_agendamentos(&auth, &db, Some("Paciente não encontrado.".into())).await;
    };
    let Some(medico) = query!(Medico, $codigo == dados.medico.clone()).get(&db).await? else {
        return tela_agendamentos(&auth, &db, Some("Médico não encontrado.".into())).await;
    };

    // duração saiu da tela por enquanto: toda consulta nova ocupa DURACAO_PADRAO (30 min)
    if horario_ocupado(&db, &medico.id, dados.data_hora, DURACAO_PADRAO, None).await? {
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
        duracao: None, // None = DURACAO_PADRAO
    };
    agendamento.save(&db).await?;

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
    // máquina de estados: bloqueia pulos inválidos (ex.: Agendado → Atendido, Em triagem → Confirmado/Solicitado)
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
    agendamento.status = status;
    agendamento.save(&db).await?; // já tem id: atualiza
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
    let pacientes = Paciente::objects().all(db).await?;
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
    // cpf é Option<String>: o icontains do Cot 0.8 só aceita campo String, então o CPF vale só se digitado inteiro
    // (com ou sem pontos: no banco ele está sempre padronizado). O telefone digitado só com números também é padronizado.
    let cpf = Some(normalizar_cpf(&q).unwrap_or_else(|_| q.clone()));
    let tel = normalizar_telefone(&q);
    // BTreeMap (≈ dict) já sabe virar JSON: não precisa de #[derive(Serialize)] nem do crate serde
    let pacientes: Vec<BTreeMap<&str, String>> = query!(Paciente, $nome.icontains(q.clone()) || $telefone.icontains(q.clone()) || $telefone.icontains(tel) || $cpf == cpf)
        .limit(10) // ≈ [:10]
        .all(&db)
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
    let pacientes = Paciente::objects().all(db).await?;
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

    Redirect::new("/recepcao/").into_response()
}
