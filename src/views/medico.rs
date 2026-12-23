use cot::Template;
use cot::auth::Auth;
use cot::error::NotFound;
use cot::html::Html;
use cot::response::{IntoResponse, Redirect, Response};
use super::recepcao::{montar_linhas, pacientes_dos_agendamentos, triagem_da_consulta, LinhaAgenda};
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use crate::models::{Agendamento, Clinica, Medico, Paciente, Prontuario, Receita, Triagem};
use cot::request::extractors::{Path, RequestForm, UrlQuery};
use std::collections::HashMap;
use chrono::Datelike; // traz o .weekday() para as datas


#[derive(Template)]
#[template(path = "medico/painel.html")]
struct MedicoTemplate {
    medicos: Vec<Medico>,       // para o <select> "Atendendo como"
    medico: Option<Medico>,     // None = ainda não escolheu
    fila: Vec<LinhaAgenda>,     // consultas de hoje desse médico
    proximo: Option<String>,    // código do 1º "Na recepção" (botão Solicitar Próximo)
    em_triagem: bool,           // há paciente em triagem (não pode ser chamado ainda)
    atual: Option<LinhaAgenda>, // quem está no consultório ou sendo chamado
    usuario: super::Usuario,
    prontuario: Option<Prontuario>, // se o paciente atual tiver prontuário, mostra o link
    triagem: Option<Triagem>,       // triagem preenchida pela recepção para o paciente atual
    receitas: Vec<Receita>,         // receitas já emitidas na consulta atual
    com_receita: Vec<String>,       // códigos das consultas da fila que têm receita (botão Imprimir)
    e_o_medico_do_pep: bool,        // true só quando o login é exatamente o médico dono deste PEP (para imprimir receita)
    agenda: Option<AgendaSemana>,
}

// um dia da agenda semanal (≈ um grupo do {% regroup %} do Django)
struct DiaAgenda {
    data: chrono::NaiveDate,
    consultas: Vec<LinhaAgenda>,
}

// a semana inteira + as datas dos botões ‹ semana anterior / próxima ›
struct AgendaSemana {
    dias: Vec<DiaAgenda>,
    hoje: chrono::NaiveDate,
    anterior: chrono::NaiveDate, // segunda-feira da semana anterior
    proxima: chrono::NaiveDate,  // segunda-feira da próxima semana
}

// GET /medico/  → abre o PEP do médico ligado a este login
pub async fn painel(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PEP) {
        return super::negado(&u);
    }
    if let Some(m) = super::medico_logado(&u, &db).await? {
        return Redirect::new(format!("/medico/{}/", m.codigo)).into_response();
    }
    // Admin sem médico ligado escolhe qual PEP abrir; quem é só Médico e não está ligado vê o aviso
    let medicos = if u.admin() { Medico::objects().all(&db).await? } else { vec![] };
    Html::new(MedicoTemplate { medicos, medico: None, fila: vec![], proximo: None, em_triagem: false, atual: None, usuario: u, prontuario: None, triagem: None, receitas: vec![], com_receita: vec![], e_o_medico_do_pep: false, agenda: None }.render()?).into_response()
}

// GET /medico/{codigo}/  → PEP desse médico, com a fila de hoje
pub async fn pep(auth: Auth, db: Database, Path(codigo): Path<String>, UrlQuery(params): UrlQuery<HashMap<String, String>>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PEP) {
        return super::negado(&u);
    }
    // só o próprio PEP (o código da URL tem que ser o do médico ligado a este login); o Admin abre qualquer um
    let proprio = super::medico_logado(&u, &db).await?.filter(|m| m.codigo == codigo);
    let medico = match proprio {
        Some(m) => m,
        None if u.admin() => match query!(Medico, $codigo == codigo).get(&db).await? {
            Some(m) => m,
            None => return Err(NotFound::with_message("Médico não encontrado").into()),
        },
        None => return super::negado(&u),
    };
    let hoje = chrono::Local::now().date_naive();
    let inicio = hoje.and_time(chrono::NaiveTime::MIN);
    let fim = inicio + chrono::Duration::days(1);
    let do_medico = &medico; // o query! não aceita &medico no meio de um &&
    let do_dia = query!(Agendamento, $medico == do_medico && $data_hora >= inicio && $data_hora < fim).all(&db).await?;
    let pacientes = pacientes_dos_agendamentos(&db, &do_dia).await?;
    let fila = montar_linhas(do_dia, &pacientes, std::slice::from_ref(&medico));

    let proximo = fila.iter().find(|a| a.status == "Na recepção").map(|a| a.codigo.clone());
    let em_triagem = fila.iter().any(|a| a.status == "Em triagem");
    let atual = fila.iter().find(|a| a.status == "Em Atendimento" || a.status == "Solicitado à Recepção").cloned();
    let prontuario = match &atual {
        Some(a) => prontuario_da_consulta(&db, &a.codigo).await?,
        None => None,
    };
    let triagem = match &atual {
        Some(a) => triagem_da_consulta(&db, &a.codigo).await?,
        None => None,
    };
    // o <select> "Atendendo como" só mostra ele mesmo; para o Admin, todos
    let medicos = if u.admin() { Medico::objects().all(&db).await? } else { vec![medico.clone()] };
    let receitas = match &atual {
        Some(a) => receitas_da_consulta(&db, &a.codigo).await?,
        None => vec![],
    };
    // shortcut: uma query por consulta da fila; se a fila ficar grande, buscar as receitas do dia numa query só
    let mut com_receita = Vec::new();
    for a in &fila {
        if !receitas_da_consulta(&db, &a.codigo).await?.is_empty() {
            com_receita.push(a.codigo.clone());
        }
    }
    let base = params
        .get("semana")
        .and_then(|d| chrono::NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) // data inválida vira None
        .unwrap_or(hoje);
    let segunda = base - chrono::Duration::days(base.weekday().num_days_from_monday() as i64);
    let ini_semana = segunda.and_time(chrono::NaiveTime::MIN);
    let fim_semana = ini_semana + chrono::Duration::days(7);
    let da_semana = query!(Agendamento, $medico == do_medico && $data_hora >= ini_semana && $data_hora < fim_semana).all(&db).await?;
    let pacientes_semana = pacientes_dos_agendamentos(&db, &da_semana).await?;
    let mut linhas = montar_linhas(da_semana, &pacientes_semana, std::slice::from_ref(&medico));
    linhas.sort_by_key(|a| a.data_hora); // ≈ .order_by("data_hora")
    let dias = (0..7)
        .map(|i| segunda + chrono::Duration::days(i))
        .map(|data| DiaAgenda { data, consultas: linhas.iter().filter(|a| a.data_hora.date() == data).cloned().collect() })
        .filter(|d| d.data.weekday().num_days_from_monday() < 5 || !d.consultas.is_empty()) // sáb/dom só se tiver consulta
        .collect();
    let agenda = Some(AgendaSemana { dias, hoje, anterior: segunda - chrono::Duration::days(7), proxima: segunda + chrono::Duration::days(7) });
    let e_o_medico_do_pep = super::medico_logado(&u, &db).await?.is_some_and(|ml| ml.id == medico.id);
    Html::new(MedicoTemplate { medicos, medico: Some(medico), fila, proximo, em_triagem, atual, usuario: u, prontuario, triagem, receitas, com_receita, e_o_medico_do_pep, agenda }.render()?).into_response()
}

// ≈ Prontuario.objects.filter(agendamento__codigo=codigo).first()
pub async fn prontuario_da_consulta(db: &Database, codigo: &str) -> cot::Result<Option<Prontuario>> {
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(db).await? else {
        return Ok(None);
    };
    let da_consulta = &agendamento; // o query! não aceita &agendamento direto
    Ok(query!(Prontuario, $agendamento == da_consulta).get(db).await?) // ? converte o erro do banco em cot::Error
}

#[derive(Form)]
pub struct ProntuarioForm {
    // Option: textarea vazia chega como None (≈ blank=True)
    pub subjetivo: Option<String>,
    pub objetivo: Option<String>,
    pub avaliacao: Option<String>,
    pub plano: Option<String>,
    pub cid: Option<String>,
}

// POST /medico/prontuario/{codigo}/  (codigo = do agendamento)
pub async fn salvar_prontuario(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<ProntuarioForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PEP) {
        return super::negado(&u);
    }
    let Some(agendamento) = query!(Agendamento, $codigo == codigo.clone()).get(&db).await? else {
        return Err(NotFound::with_message("Consulta não encontrada").into());
    };
    // só o médico da consulta escreve nela (≈ has_object_permission), e só antes de finalizar:
    // consulta "Atendido" fica travada (SOAP e receita), igual ao agendamento
    if !super::e_medico_da_consulta(&u, &db, &agendamento).await? || agendamento.status == "Atendido" {
        return super::negado(&u);
    }
    let FormResult::Ok(dados) = form else {
        return Err(NotFound::with_message("Formulário inválido").into());
    };
    // para voltar ao PEP do médico dessa consulta
    let medico_id = *agendamento.medico.primary_key();
    let Some(medico) = query!(Medico, $id == medico_id).get(&db).await? else {
        return Err(NotFound::with_message("Médico não encontrado").into());
    };

    // ≈ update_or_create: se a consulta já tem prontuário, atualiza; senão, cria
    let mut prontuario = match prontuario_da_consulta(&db, &codigo).await? {
        Some(p) => p,
        None => Prontuario {
            id: Auto::auto(),
            codigo: uuid::Uuid::new_v4().to_string(),
            agendamento: agendamento.into(),
            subjetivo: String::new(),
            objetivo: String::new(),
            avaliacao: String::new(),
            plano: String::new(),
            cid: String::new(),
            atualizado_em: chrono::Local::now().naive_local(),
        },
    };
    prontuario.subjetivo = dados.subjetivo.unwrap_or_default(); // None vira ""
    prontuario.objetivo = dados.objetivo.unwrap_or_default();
    prontuario.avaliacao = dados.avaliacao.unwrap_or_default();
    prontuario.plano = dados.plano.unwrap_or_default();
    prontuario.cid = dados.cid.unwrap_or_default();
    prontuario.atualizado_em = chrono::Local::now().naive_local();
    prontuario.save(&db).await?;

    Redirect::new(format!("/medico/{}/", medico.codigo)).into_response()
}
// ≈ Receita.objects.filter(agendamento__codigo=codigo).order_by("-emitida_em")
pub async fn receitas_da_consulta(db: &Database, codigo: &str) -> cot::Result<Vec<Receita>> {
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(db).await? else {
        return Ok(vec![]);
    };
    let da_consulta = &agendamento; // o query! não aceita &agendamento direto
    let mut receitas = query!(Receita, $agendamento == da_consulta).all(db).await?;
    receitas.sort_by_key(|r| std::cmp::Reverse(r.emitida_em)); // mais recente primeiro
    Ok(receitas)
}

#[derive(Form)]
pub struct ReceitaForm {
    // String (sem Option): obrigatórios (≈ blank=False)
    pub medicamento: String,
    pub posologia: String,
}

// POST /medico/receita/{codigo}/  (codigo = do agendamento). Cada envio cria uma receita nova.
pub async fn emitir_receita(auth: Auth, db: Database, Path(codigo): Path<String>, RequestForm(form): RequestForm<ReceitaForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PEP) {
        return super::negado(&u);
    }
    let Some(agendamento) = query!(Agendamento, $codigo == codigo).get(&db).await? else {
        return Err(NotFound::with_message("Consulta não encontrada").into());
    };
    // só o médico da consulta escreve nela (≈ has_object_permission), e só antes de finalizar:
    // consulta "Atendido" fica travada (SOAP e receita), igual ao agendamento
    if !super::e_medico_da_consulta(&u, &db, &agendamento).await? || agendamento.status == "Atendido" {
        return super::negado(&u);
    }
    let FormResult::Ok(dados) = form else {
        return Err(NotFound::with_message("Preencha medicamento e posologia").into());
    };
    let medico_id = *agendamento.medico.primary_key();
    let Some(medico) = query!(Medico, $id == medico_id).get(&db).await? else {
        return Err(NotFound::with_message("Médico não encontrado").into());
    };

    let mut receita = Receita {
        id: Auto::auto(),
        codigo: uuid::Uuid::new_v4().to_string(),
        agendamento: agendamento.into(),
        medicamento: dados.medicamento,
        posologia: dados.posologia,
        emitida_em: chrono::Local::now().naive_local(),
    };
    receita.save(&db).await?;

    Redirect::new(format!("/medico/{}/", medico.codigo)).into_response()
}

#[derive(Template)]
#[template(path = "medico/receita_imprimir.html")]
struct ReceitaImprimirTemplate {
    clinica: Clinica,
    paciente: Paciente,
    nascimento: String,
    medico: Medico,
    receitas: Vec<Receita>,
    emitida_em: chrono::NaiveDateTime,
}

// GET /medico/consulta/{codigo}/receita/  (codigo = do agendamento)
// Um receituário HTML pronto para impressão direta no navegador (window.print()), sem baixar arquivo.
pub async fn documento_receita(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    // SÓ o médico imprime/reimprime receita (nem recepção nem Admin): precisa de um Medico ligado ao login
    let Some(medico_logado) = super::medico_logado(&u, &db).await? else {
        return super::negado(&u);
    };
    let Some(agendamento) = query!(Agendamento, $codigo == codigo.clone()).get(&db).await? else {
        return Err(NotFound::with_message("Consulta não encontrada").into());
    };
    let mut receitas = receitas_da_consulta(&db, &codigo).await?;
    receitas.reverse(); // vem a mais recente primeiro; no papel, na ordem em que foram escritas
    let Some(ultima) = receitas.last() else {
        return Err(NotFound::with_message("Nenhuma receita nesta consulta").into());
    };
    let emitida_em = ultima.emitida_em;
    // consulta → paciente e médico (≈ agendamento.paciente, agendamento.medico)
    let (paciente_id, medico_id) = (*agendamento.paciente.primary_key(), *agendamento.medico.primary_key());
    let (Some(paciente), Some(medico)) = (
        query!(Paciente, $id == paciente_id).get(&db).await?,
        query!(Medico, $id == medico_id).get(&db).await?,
    ) else {
        return Err(NotFound::with_message("Paciente ou médico não encontrado").into());
    };
    // só o médico que gerou a receita (médico daquela consulta) pode imprimir/reimprimir
    if agendamento.medico.primary_key() != &medico_logado.id {
        return super::negado(&u);
    }

    let nascimento = match paciente.nascimento {
        Some(d) => d.format("%d/%m/%Y").to_string(),
        None => "não informada".to_string(),
    };

    let clinica = super::clinica_atual(&db).await?;
    Html::new(
        ReceitaImprimirTemplate { clinica, paciente, nascimento, medico, receitas, emitida_em }.render()?
    )
    .into_response()
}

