use cot::Template;
use cot::auth::Auth;
use cot::db::{Auto, Database, Model, query};
use cot::form::{Form, FormResult};
use cot::html::Html;
use cot::request::extractors::RequestForm;
use cot::response::{IntoResponse, Redirect, Response};
use cot::auth::db::DatabaseUser;
use cot::common_types::Password;
use crate::models::{normalizar_telefone, parse_valor_reais, Clinica, Funcao, Medico, Perfil};

#[derive(Debug, Template)]
#[template(path = "controle/painel.html")]
struct ControleTemplate { usuario: super::Usuario }

// GET /controle/
pub async fn painel(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    Html::new(ControleTemplate { usuario: u }.render()?).into_response()
}

// ================= MÉDICOS =================
// Lista e edição exclusiva dos dados do médico (CRM, especialidade, telefones e valor da consulta).
// O cadastro inicial é feito junto com o login, em Criar acesso (/cadastro/).

#[derive(Form)]
pub struct MedicoEditarForm {
    pub codigo: String,
    pub nome: String,
    pub crm: String,
    pub especialidade: String,
    pub telefone: String,
    pub telefone2: Option<String>,
    pub valor_consulta: Option<String>,
}

#[derive(Template)]
#[template(path = "controle/medicos.html")]
struct MedicosTemplate {
    medicos: Vec<Medico>, // ≈ {"medicos": Medico.objects.all()}
    salvo: bool,
    erro: Option<String>,
    usuario: super::Usuario,
}

async fn tela_medicos(auth: &Auth, db: &Database, salvo: bool, erro: Option<String>) -> cot::Result<Response> {
    let medicos = Medico::objects().all(db).await?;
    let usuario = super::usuario(auth, db).await?;
    Html::new(MedicosTemplate { medicos, salvo, erro, usuario }.render()?).into_response()
}

// GET /controle/medicos/
pub async fn medicos_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    tela_medicos(&auth, &db, false, None).await
}

// POST /controle/medicos/ — única rota que edita os dados do médico (inclusive valor da consulta)
pub async fn medicos_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<MedicoEditarForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    let FormResult::Ok(dados) = form else {
        return tela_medicos(&auth, &db, false, Some("Preencha nome, CRM, especialidade e telefone.".into())).await;
    };
    let Some(mut medico) = query!(Medico, $codigo == dados.codigo.clone()).get(&db).await? else {
        return tela_medicos(&auth, &db, false, Some("Médico não encontrado.".into())).await;
    };
    let nome = dados.nome.trim().to_string();
    let crm = dados.crm.trim().to_string();
    let especialidade = dados.especialidade.trim().to_string();
    let telefone = normalizar_telefone(&dados.telefone);
    if nome.is_empty() || crm.is_empty() || especialidade.is_empty() || telefone.is_empty() {
        return tela_medicos(&auth, &db, false, Some("Preencha nome, CRM, especialidade e telefone.".into())).await;
    }
    let telefone2 = dados.telefone2.map(|t| normalizar_telefone(&t)).filter(|t| !t.is_empty());
    let valor_consulta_centavos = match dados
        .valor_consulta
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_valor_reais)
        .transpose()
    {
        Ok(v) => v,
        Err(msg) => return tela_medicos(&auth, &db, false, Some(msg.into())).await,
    };
    // CRM é único: recusa se já pertence a outro médico
    if query!(Medico, $crm == crm.clone()).get(&db).await?.is_some_and(|outro| outro.codigo != medico.codigo) {
        return tela_medicos(&auth, &db, false, Some(format!("Já existe outro médico com o CRM {crm}."))).await;
    }

    medico.nome = nome.clone();
    medico.crm = crm;
    medico.especialidade = especialidade;
    medico.telefone = telefone;
    medico.telefone2 = telefone2;
    medico.valor_consulta_centavos = valor_consulta_centavos;
    medico.save(&db).await?;
    // mantém o nome de exibição do Perfil sincronizado se o médico tiver login ligado
    if let Some(login) = medico.usuario {
        if let Some(mut perfil) = query!(Perfil, $usuario == login).get(&db).await? {
            perfil.nome = nome;
            perfil.save(&db).await?;
        }
    }
    super::avisar_agenda();
    tela_medicos(&auth, &db, true, None).await
}

// ================= ACESSOS (funções de cada login) =================

// os checkboxes marcados viram nomes de função (o desmarcado não é enviado → None)
pub fn marcadas(admin: &Option<String>, gerente: &Option<String>, recepcionista: &Option<String>, chamados: &Option<String>) -> Vec<&'static str> {
    [(admin, "Admin"), (gerente, "Gerente"), (recepcionista, "Recepcionista"), (chamados, "Chamados")]
        .into_iter()
        .filter(|(marcado, _)| marcado.is_some())
        .map(|(_, nome)| nome)
        .collect()
}

// troca todas as funções de `nome` pelas escolhidas (≈ user.groups.set([...])).
// `novo_medico` (novo ou editado) é gravado ligado a este login. A função "Médico" vem
// sempre do Medico ligado (o checkbox "Médico" cria/edita/desliga esse Medico).
// Ok(Err(texto)) = escolha inválida, nada foi gravado.
pub async fn gravar_funcoes(db: &Database, nome: &str, mut escolhidas: Vec<&'static str>, novo_medico: Option<Medico>) -> cot::Result<Result<(), String>> {
    let nome_s = nome.to_string();
    let dele = Some(nome_s.clone());
    if novo_medico.is_some() || query!(Medico, $usuario == dele).get(db).await?.is_some() {
        escolhidas.push("Médico");
    }
    if escolhidas.is_empty() {
        return Ok(Err("Escolha pelo menos uma função.".into()));
    }

    if let Some(mut m) = novo_medico {
        m.usuario = Some(nome_s.clone());
        m.save(db).await?;
    }
    query!(Funcao, $usuario == nome_s.clone()).delete(db).await?;
    for funcao in escolhidas {
        Funcao { id: Auto::auto(), codigo: uuid::Uuid::new_v4().to_string(), usuario: nome_s.clone(), nome: funcao.into() }
            .save(db)
            .await?;
    }
    Ok(Ok(()))
}

pub struct LinhaAcesso {
    pub nome: String,
    pub funcoes: Vec<String>,
    pub pessoa: Option<String>, // nome da pessoa (Perfil); None em login antigo sem perfil
    pub medico: Option<Medico>, // médico ligado a este login, se houver (CRM, especialidade)
}

#[derive(Template)]
#[template(path = "controle/acessos.html")]
struct AcessosTemplate {
    acessos: Vec<LinhaAcesso>,
    erro: Option<String>,
    usuario: super::Usuario,
}

async fn tela_acessos(auth: &Auth, db: &Database, erro: Option<String>) -> cot::Result<Response> {
    let perfis = Perfil::objects().all(db).await?;
    let medicos = Medico::objects().all(db).await?;
    let mut acessos = Vec::new();
    for user in DatabaseUser::objects().all(db).await? {
        let nome = user.username().to_string();
        let funcoes = super::funcoes_de(db, &nome).await?;
        let pessoa = perfis.iter().find(|p| p.usuario == nome).map(|p| p.nome.clone());
        let medico = medicos.iter().find(|m| m.usuario.as_deref() == Some(nome.as_str())).cloned();
        acessos.push(LinhaAcesso { nome, funcoes, pessoa, medico });
    }
    Html::new(AcessosTemplate { acessos, erro, usuario: super::usuario(auth, db).await? }.render()?).into_response()
}

#[derive(Form)]
pub struct AcessoForm {
    username: String,
    nome: String, // nome da pessoa (Perfil)
    admin: Option<String>,
    gerente: Option<String>,
    recepcionista: Option<String>,
    chamados: Option<String>,
    senha: Option<Password>, // vazio = não troca a senha
    confirmar_senha: Option<Password>,
}

// GET /controle/acessos/
pub async fn acessos_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    tela_acessos(&auth, &db, None).await
}

// POST /controle/acessos/  → troca funções, nome e senha do login (dados do médico só em /controle/medicos/)
pub async fn acessos_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<AcessoForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?; // ≈ @user_passes_test
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    let FormResult::Ok(dados) = form else {
        return tela_acessos(&auth, &db, Some("Escolha o usuário.".into())).await;
    };
    let Some(mut conta) = DatabaseUser::get_by_username(&db, &dados.username).await? else {
        return tela_acessos(&auth, &db, Some("Usuário não encontrado.".into())).await;
    };
    // nova senha (opcional): confere antes de gravar qualquer coisa, mesmas regras do /cadastro/
    if let Some(senha) = &dados.senha {
        if senha.as_str().chars().count() < 8 {
            return tela_acessos(&auth, &db, Some("A senha precisa ter pelo menos 8 caracteres.".into())).await;
        }
        if dados.confirmar_senha.as_ref().map(|c| c.as_str()) != Some(senha.as_str()) {
            return tela_acessos(&auth, &db, Some("As senhas não conferem.".into())).await;
        }
    }
    let escolhidas = marcadas(&dados.admin, &dados.gerente, &dados.recepcionista, &dados.chamados);
    // não deixa o admin tirar o próprio Admin e ficar trancado para fora das Configurações
    if dados.username == u.nome && !escolhidas.contains(&"Admin") {
        return tela_acessos(&auth, &db, Some("Você não pode tirar a função Admin de si mesmo.".into())).await;
    }
    let login = dados.username.clone();
    // gravar_funcoes mantém automaticamente a função "Médico" se houver um Medico ligado a este login
    if let Err(erro) = gravar_funcoes(&db, &login, escolhidas, None).await? {
        return tela_acessos(&auth, &db, Some(erro)).await;
    }
    // ≈ Profile.objects.update_or_create(user=..., defaults={"nome": ...})
    let mut perfil = query!(Perfil, $usuario == login.clone()).get(&db).await?.unwrap_or(Perfil {
        id: Auto::auto(),
        codigo: uuid::Uuid::new_v4().to_string(),
        usuario: login.clone(),
        nome: String::new(),
    });
    perfil.nome = dados.nome;
    perfil.save(&db).await?;
    // ≈ user.set_password(...); user.save()
    if let Some(senha) = &dados.senha {
        conta.set_password(senha);
        conta.save(&db).await?;
        if conta.username() == u.nome {
            auth.login(Box::new(conta)).await?; // a própria senha: renova a sessão (≈ update_session_auth_hash)
        }
    }
    Redirect::new("/controle/acessos/").into_response()
}

// ================= CLÍNICA (cadastro único + opção de desativar chamada) =================

#[derive(Form)]
pub struct ClinicaForm {
    pub nome: String,
    pub cnpj: Option<String>,
    pub telefone: Option<String>,
    pub email: Option<String>,
    pub endereco: Option<String>,
    pub chamada_ativa: Option<String>, // checkbox desmarcado não é enviado → None
}

#[derive(Template)]
#[template(path = "controle/clinica.html")]
struct ClinicaTemplate {
    clinica: Clinica,
    salvo: bool,
    erro: Option<String>,
    usuario: super::Usuario,
}

async fn tela_clinica(auth: &Auth, db: &Database, salvo: bool, erro: Option<String>) -> cot::Result<Response> {
    let clinica = super::clinica_atual(db).await?;
    let usuario = super::usuario(auth, db).await?;
    Html::new(ClinicaTemplate { clinica, salvo, erro, usuario }.render()?).into_response()
}

// GET /controle/clinica/
pub async fn clinica_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    tela_clinica(&auth, &db, false, None).await
}

// POST /controle/clinica/
pub async fn clinica_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<ClinicaForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    let FormResult::Ok(dados) = form else {
        return tela_clinica(&auth, &db, false, Some("Preencha o nome da clínica.".into())).await;
    };
    let nome = dados.nome.trim().to_string();
    if nome.is_empty() {
        return tela_clinica(&auth, &db, false, Some("Preencha o nome da clínica.".into())).await;
    }
    let mut clinica = Clinica::objects().all(&db).await?.into_iter().next().unwrap_or_else(|| {
        let mut c = Clinica::padrao();
        c.codigo = uuid::Uuid::new_v4().to_string();
        c
    });
    clinica.nome = nome;
    clinica.cnpj = dados.cnpj.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    clinica.telefone = dados.telefone.map(|s| normalizar_telefone(&s)).filter(|s| !s.is_empty());
    clinica.email = dados.email.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    clinica.endereco = dados.endereco.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    clinica.chamada_ativa = dados.chamada_ativa.is_some();
    clinica.save(&db).await?;
    super::avisar_agenda();
    tela_clinica(&auth, &db, true, None).await
}

// ================= CONFIGURAÇÃO DA AGENDA (página própria em /controle/agenda/) =================

#[derive(Form)]
pub struct AgendaConfigForm {
    pub duracao_padrao: Option<i32>, // tempo padrão da consulta (minutos)
    pub dia_1: Option<String>,       // Seg
    pub dia_2: Option<String>,       // Ter
    pub dia_3: Option<String>,       // Qua
    pub dia_4: Option<String>,       // Qui
    pub dia_5: Option<String>,       // Sex
    pub dia_6: Option<String>,       // Sáb
    pub dia_7: Option<String>,       // Dom
}

#[derive(Template)]
#[template(path = "controle/agenda.html")]
struct AgendaConfigTemplate {
    clinica: Clinica,
    salvo: bool,
    erro: Option<String>,
    usuario: super::Usuario,
}

async fn tela_agenda_config(auth: &Auth, db: &Database, salvo: bool, erro: Option<String>) -> cot::Result<Response> {
    let clinica = super::clinica_atual(db).await?;
    let usuario = super::usuario(auth, db).await?;
    Html::new(AgendaConfigTemplate { clinica, salvo, erro, usuario }.render()?).into_response()
}

// GET /controle/agenda/
pub async fn agenda_page(auth: Auth, db: Database) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    tela_agenda_config(&auth, &db, false, None).await
}

// POST /controle/agenda/
pub async fn agenda_submit(auth: Auth, db: Database, RequestForm(form): RequestForm<AgendaConfigForm>) -> cot::Result<Response> {
    let u = super::usuario(&auth, &db).await?;
    if !u.pode(super::CONFIGURACOES) {
        return super::negado(&u);
    }
    let FormResult::Ok(dados) = form else {
        return tela_agenda_config(&auth, &db, false, Some("Dados inválidos para a configuração da agenda.".into())).await;
    };
    let duracao_padrao = dados.duracao_padrao.unwrap_or(crate::models::DURACAO_PADRAO);
    if !(5..=240).contains(&duracao_padrao) {
        return tela_agenda_config(&auth, &db, false, Some("O tempo de atendimento deve ficar entre 5 e 240 minutos.".into())).await;
    }
    let dias: Vec<&str> = [
        (dados.dia_1.is_some(), "1"),
        (dados.dia_2.is_some(), "2"),
        (dados.dia_3.is_some(), "3"),
        (dados.dia_4.is_some(), "4"),
        (dados.dia_5.is_some(), "5"),
        (dados.dia_6.is_some(), "6"),
        (dados.dia_7.is_some(), "7"),
    ]
    .into_iter()
    .filter_map(|(marcado, num)| marcado.then_some(num))
    .collect();
    if dias.is_empty() {
        return tela_agenda_config(&auth, &db, false, Some("Selecione pelo menos um dia de atendimento.".into())).await;
    }
    let mut clinica = Clinica::objects().all(&db).await?.into_iter().next().unwrap_or_else(|| {
        let mut c = Clinica::padrao();
        c.codigo = uuid::Uuid::new_v4().to_string();
        c
    });
    clinica.duracao_padrao = Some(duracao_padrao);
    clinica.dias_atendimento = Some(dias.join(","));
    clinica.save(&db).await?;
    super::avisar_agenda();
    tela_agenda_config(&auth, &db, true, None).await
}
