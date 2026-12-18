use cot::Template;
use cot::Body;
use crate::documentos::{documento_timbrado, paragrafo, MIME_DOCX};
use cot::auth::Auth;
use cot::error::NotFound;
use cot::html::Html;
use cot::response::{IntoResponse, Redirect, Response};
use super::gestao::{montar_linhas, LinhaAgenda};
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::request::extractors::{Path, RequestForm};
use crate::models::{Agendamento, Medico, Paciente, Prontuario, Receita};


#[derive(Template)]
#[template(path = "medico/painel.html")]
struct MedicoTemplate {
    medicos: Vec<Medico>,       // para o <select> "Atendendo como"
    medico: Option<Medico>,     // None = ainda não escolheu
    fila: Vec<LinhaAgenda>,     // consultas de hoje desse médico
    proximo: Option<String>,    // código do 1º "Na recepção" (botão Solicitar Próximo)
    atual: Option<LinhaAgenda>, // quem está no consultório ou sendo chamado
    usuario: super::Usuario,
    prontuario: Option<Prontuario>, // se o paciente atual tiver prontuário, mostra o link
    receitas: Vec<Receita>,         // receitas já emitidas na consulta atual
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
    Html::new(MedicoTemplate { medicos, medico: None, fila: vec![], proximo: None, atual: None, usuario: u, prontuario: None, receitas: vec![] }.render()?).into_response()
}

// GET /medico/{codigo}/  → PEP desse médico, com a fila de hoje
pub async fn pep(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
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
    let pacientes = Paciente::objects().all(&db).await?;
    let fila = montar_linhas(do_dia, &pacientes, std::slice::from_ref(&medico));

    let proximo = fila.iter().find(|a| a.status == "Na recepção").map(|a| a.codigo.clone());
    let atual = fila.iter().find(|a| a.status == "Em Atendimento" || a.status == "Solicitado à Recepção").cloned();
        let prontuario = match &atual {
        Some(a) => prontuario_da_consulta(&db, &a.codigo).await?,
        None => None,
    };
    // o <select> "Atendendo como" só mostra ele mesmo; para o Admin, todos
    let medicos = if u.admin() { Medico::objects().all(&db).await? } else { vec![medico.clone()] };
    let receitas = match &atual {
        Some(a) => receitas_da_consulta(&db, &a.codigo).await?,
        None => vec![],
    };
    Html::new(MedicoTemplate { medicos, medico: Some(medico), fila, proximo, atual, usuario: u, prontuario, receitas }.render()?).into_response()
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
    // só o médico da consulta escreve nela (≈ has_object_permission)
    if !super::e_medico_da_consulta(&u, &db, &agendamento).await? {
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
    // só o médico da consulta escreve nela (≈ has_object_permission)
    if !super::e_medico_da_consulta(&u, &db, &agendamento).await? {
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

// GET /medico/consulta/{codigo}/receita/  (codigo = do agendamento)
// Um documento por consulta com todas as receitas dela, um remédio por linha.
// ≈ gerar_documento_boletim() do SisUni: devolve o .docx no timbrado, sem converter para PDF
pub async fn documento_receita(auth: Auth, db: Database, Path(codigo): Path<String>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::PACIENTES) {
        return super::negado(&u);
    }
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
    // reimprimir: a recepção, de qualquer paciente; o médico, só dos pacientes dele (de qualquer médico)
    if !super::ve_paciente(&u, &db, &paciente).await? {
        return super::negado(&u);
    }

    let nascimento = match paciente.nascimento {
        Some(d) => d.format("%d/%m/%Y").to_string(),
        None => "não informada".to_string(),
    };
    // (texto, negrito, tamanho em pt, centralizado)
    let mut corpo = vec![
        paragrafo("RECEITUÁRIO", true, 14, true),
        paragrafo(&format!("Paciente: {}", paciente.nome), false, 11, false),
        paragrafo(&format!("Data de nascimento: {nascimento}"), false, 11, false),
        paragrafo("", false, 11, false),
    ];
    // ≈ for i, r in enumerate(receitas, start=1)
    for (i, r) in receitas.iter().enumerate() {
        corpo.push(paragrafo(&format!("{}. {}", i + 1, r.medicamento), true, 12, false));
        corpo.push(paragrafo(&r.posologia, false, 11, false));
    }
    corpo.extend([
        paragrafo("\n\n\n", false, 11, false), // espaço para a assinatura
        paragrafo("________________________________________", false, 11, true),
        paragrafo(&medico.nome, false, 10, true),
        paragrafo(&format!("{} • {}", medico.especialidade, medico.crm), false, 10, true), // o crm já vem com "CRM-SP"
        paragrafo(&format!("Emitida em {}", emitida_em.format("%d/%m/%Y às %H:%M")), false, 10, true),
    ]);
    let corpo = corpo.concat();
    let docx = documento_timbrado(&corpo).map_err(cot::Error::internal)?;

    // só ASCII no nome: com acento ("Otávio") o cabeçalho HTTP fica inválido e é descartado
    let nome = format!("RECEITA_{}.docx", emitida_em.format("%d-%m-%Y_%H%M"));
    // inline (≈ as_attachment=False): o navegador decide se abre ou pergunta
    Body::fixed(docx)
        .with_header("content-type", MIME_DOCX)
        .with_header("content-disposition", format!("inline; filename=\"{nome}\""))
        .into_response()
}

