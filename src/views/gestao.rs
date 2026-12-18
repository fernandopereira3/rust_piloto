use cot::Template;
use cot::auth::Auth;
use cot::html::Html;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use cot::error::NotFound;
use cot::request::extractors::Path;
use crate::models::{Agendamento, Medico, Paciente, Prontuario, Receita, DURACAO_PADRAO, STATUS};
use super::medico::{prontuario_da_consulta, receitas_da_consulta};

#[derive(Template)]
#[template(path = "gestao/painel.html")]
struct GestaoTemplate {
    hoje: chrono::NaiveDate,
    agenda: Vec<LinhaAgenda>, // agendamentos de hoje, em ordem de horário
    // números dos cartões do topo (≈ .filter(status=...).count())
    total: usize, // sem os cancelados
    confirmados: usize,
    atendidos: usize,
    faltas: usize,
    usuario: super::Usuario,
}

// GET /gestao/  (Agenda do Dia)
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

    let conta = |status: &str| agenda.iter().filter(|a| a.status == status).count();
    let (confirmados, atendidos, faltas) = (conta("Confirmado"), conta("Atendido"), conta("Faltou"));
    let total = agenda.len() - conta("Cancelado");

    Html::new(GestaoTemplate { hoje, agenda, total, confirmados, atendidos, faltas, usuario: u }.render()?).into_response()
}

#[derive(Form)]
pub struct PacienteForm {
    pub nome: String,
    pub nascimento: Option<chrono::NaiveDate>,
    pub telefone: String,
    pub convenio: Option<String>,
    pub email: Option<String>,
    pub cpf: Option<String>,
}

#[derive(Template)]
#[template(path = "gestao/pacientes.html")]
struct PacientesTemplate {
    pacientes: Vec<Paciente>,
    erro: Option<String>,
    usuario: super::Usuario,
}

// monta a tela (usada pelo GET e pelo POST com erro)
async fn tela_pacientes(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let usuario = super::usuario(auth, db).await?;
    let mut pacientes = Paciente::objects().all(db).await?;
    if !usuario.pode(super::RECEPCAO) {
        // médico: só os pacientes que têm agendamento (não cancelado) com ele
        let ids: Vec<Auto<i64>> = match super::medico_logado(&usuario, db).await? {
            Some(m) => {
                let dele = &m; // o query! não aceita &m direto
                query!(Agendamento, $medico == dele).all(db).await?.iter()
                    .filter(|a| a.status != "Cancelado")
                    .map(|a| *a.paciente.primary_key())
                    .collect()
            }
            None => vec![],
        };
        pacientes.retain(|p| ids.contains(&p.id)); // ≈ .filter(id__in=ids)
    }
    Html::new(PacientesTemplate { pacientes, erro, usuario }.render()?).into_response()
}

// GET /gestao/pacientes/
pub async fn pacientes_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PACIENTES) {
        return super::negado(&u);
    }
    tela_pacientes(&auth, &db, None).await
}

// POST /gestao/pacientes/
pub async fn pacientes_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<PacienteForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::RECEPCAO) {
        return super::negado(&u);
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_pacientes(&auth, &db, Some("Preencha nome e telefone.".into())).await,
    };

    // ≈ clean_cpf(): CPF é unique, então avisa antes de o banco recusar
    if dados.cpf.is_some() && query!(Paciente, $cpf == dados.cpf.clone()).get(&db).await?.is_some() {
        return tela_pacientes(&auth, &db, Some("Já existe um paciente com esse CPF.".into())).await;
    }

    let mut paciente = Paciente {
        id: Auto::auto(),
        codigo: uuid::Uuid::new_v4().to_string(), // ≈ default=uuid.uuid4
        nome: dados.nome,
        nascimento: dados.nascimento,
        telefone: dados.telefone,
        convenio: dados.convenio,
        email: dados.email,
        cpf: dados.cpf,
    };
    paciente.save(&db).await?;

    // ≈ return redirect(...): evita cadastrar de novo se apertar F5
    Redirect::new("/gestao/pacientes/").into_response()
}

#[derive(Template)]
#[template(path = "gestao/paciente_editar.html")]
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

// POST /gestao/pacientes/{codigo}/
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

    // ≈ Paciente.objects.filter(cpf=cpf).exclude(pk=paciente.pk).exists()
    if dados.cpf.is_some() && query!(Paciente, $cpf == dados.cpf.clone()).get(&db).await?.is_some_and(|o| o.id != paciente.id) {
        return tela_editar(u, paciente, Some("Já existe outro paciente com esse CPF.".into()));
    }

    paciente.nome = dados.nome;
    paciente.nascimento = dados.nascimento;
    paciente.telefone = dados.telefone;
    paciente.convenio = dados.convenio;
    paciente.email = dados.email;
    paciente.cpf = dados.cpf;
    paciente.save(&db).await?; // já tem id: atualiza em vez de criar

    Redirect::new("/gestao/pacientes/").into_response()
}

pub struct ConsultaFicha {
    pub linha: LinhaAgenda,
    pub prontuario: Option<Prontuario>, // None = médico não escreveu SOAP
    pub receitas: Vec<Receita>,
}

#[derive(Template)]
#[template(path = "gestao/paciente_ficha.html")]
struct FichaPacienteTemplate {
    consultas: Vec<ConsultaFicha>, // histórico, mais recente primeiro
    paciente: Paciente,
    usuario: super::Usuario,
}

// GET /gestao/pacientes/{codigo}/ficha/  (≈ DetailView)
pub async fn ficha_paciente(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PACIENTES) {
        return super::negado(&u);
    }
    let Some(paciente) = query!(Paciente, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Paciente não encontrado").into());
    };
    // ≈ has_object_permission: o médico só abre a ficha dos pacientes dele
    if !super::ve_paciente(&u, &db, &paciente).await? {
        return super::negado(&u);
    }
    // ≈ Agendamento.objects.filter(paciente=paciente)
    let dele = query!(Agendamento, $paciente == &paciente).all(&db).await?;
    let medicos = Medico::objects().all(&db).await?;
    let mut consultas = montar_linhas(dele, std::slice::from_ref(&paciente), &medicos);
    consultas.reverse(); // ≈ .order_by("-data_hora")
    let mut historico = Vec::new();
    for linha in consultas {
        let prontuario = prontuario_da_consulta(&db, &linha.codigo).await?;
        let mut receitas = receitas_da_consulta(&db, &linha.codigo).await?;
        receitas.reverse(); // na ordem em que o médico escreveu
        historico.push(ConsultaFicha { linha, prontuario, receitas });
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
    pub voltar: Option<String>, // só na edição: "/gestao/" quando veio da Agenda do Dia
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

// junta cada agendamento com o paciente e o médico dele, em ordem de horário.
// Usada pela Agenda do Dia (/gestao/) e pela lista de agendamentos.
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
#[template(path = "gestao/agendamentos.html")]
struct AgendamentosTemplate {
    agendamentos: Vec<LinhaAgenda>,
    pacientes: Vec<Paciente>, // para o <select> de paciente
    medicos: Vec<Medico>,     // para o <select> de médico
    status_opcoes: [&'static str; 9], // as <option> do status (≈ choices)
    editando: Option<LinhaAgenda>,    // usado pelo _campos_agendamento.html; aqui sempre None (novo)
    erro: Option<String>,
    usuario: super::Usuario,
}

// monta a tela (usada pelo GET e pelo POST com erro)
async fn tela_agendamentos(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let pacientes = Paciente::objects().all(db).await?;
    let medicos = Medico::objects().all(db).await?;
    let agendamentos = montar_linhas(Agendamento::objects().all(db).await?, &pacientes, &medicos);

    Html::new(AgendamentosTemplate { agendamentos, pacientes, medicos, status_opcoes: STATUS, editando: None, erro, usuario: super::usuario(auth, db).await? }.render()?).into_response()
}

// GET /gestao/agendamentos/
pub async fn agendamentos_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    tela_agendamentos(&auth, &db, None).await
}

// POST /gestao/agendamentos/
pub async fn agendamentos_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<AgendamentoForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_agendamentos(&auth, &db, Some("Preencha paciente, médico, data e hora.".into())).await,
    };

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

    Redirect::new("/gestao/agendamentos/").into_response()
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
    pub voltar: Option<String>, // "/gestao/" quando vem da Agenda do Dia
}

// POST /gestao/agendamentos/{codigo}/status/  (cancelar agora é só mudar o status: o histórico fica)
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
    // ≈ validar choices: o valor vem do navegador, então só aceita os de STATUS
    let dados = match form {
        FormResult::Ok(dados) if STATUS.contains(&dados.status.as_str()) => dados,
        _ if !recepcao => return super::negado(&u), // o médico não pode ver a tela de agendamentos
        _ => return tela_agendamentos(&auth, &db, Some("Status inválido.".into())).await,
    };
    let status = dados.status;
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
#[template(path = "gestao/agendamento_editar.html")]
struct EditarAgendamentoTemplate {
    editando: Option<LinhaAgenda>, // sempre Some aqui; é Option para o include servir às duas telas
    pacientes: Vec<Paciente>,
    medicos: Vec<Medico>,
    erro: Option<String>,
    usuario: super::Usuario,
}

// monta a tela de edição (usada pelo GET e pelo POST com erro)
async fn tela_editar_agendamento(auth: &Auth, db: &Database, agendamento: Agendamento, erro: Option<String>) -> cot::Result<Response> {
    let pacientes = Paciente::objects().all(db).await?;
    let medicos = Medico::objects().all(db).await?;
    let editando = montar_linhas(vec![agendamento], &pacientes, &medicos).pop(); // a única linha
    Html::new(EditarAgendamentoTemplate { editando, pacientes, medicos, erro, usuario: super::usuario(auth, db).await? }.render()?).into_response()
}

// GET /gestao/agendamentos/{codigo}/
pub async fn editar_agendamento(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    tela_editar_agendamento(&auth, &db, agendamento, None).await
}

// POST /gestao/agendamentos/{codigo}/
pub async fn editar_agendamento_submit(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<AgendamentoForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::AGENDA) {
        return super::negado(&u);
    }
    let Some(mut agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Agendamento não encontrado").into());
    };
    let dados = match form {
        FormResult::Ok(dados) => dados,
        FormResult::ValidationError(_) => return tela_editar_agendamento(&auth, &db, agendamento, Some("Preencha paciente, médico, data e hora.".into())).await,
    };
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
        Some(v) if v == "/gestao/" || v.starts_with("/medico/") => v,
        _ => "/gestao/agendamentos/",
    }
}