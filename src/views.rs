use std::sync::OnceLock;
use tokio::sync::broadcast;
use cot::auth::Auth;
use cot::db::{Database, Model, query};
use cot::response::{IntoResponse, Redirect, Response};
use crate::models::{Agendamento, Clinica, Funcao, Medico, Perfil};
pub mod auth;
pub mod controle;
pub mod recepcao;
pub mod medico;
pub mod paciente;
pub mod financeiro;

// ================= PERMISSÕES =================
// Quem entra em cada área (≈ permissões do Django). Área nova (ex.: financeiro) = uma
// constante aqui + `if !u.pode(AREA)` nas views dela. Basta UMA função da pessoa estar na lista.
pub const AGENDA: &[&str] = &["Admin", "Gerente", "Recepcionista"]; // agenda do dia, agendamentos
pub const PACIENTES: &[&str] = &["Recepcionista", "Médico"]; // lista e ficha com histórico (todos os pacientes)
pub const RECEPCAO: &[&str] = &["Recepcionista"]; // vê todos os pacientes, cadastra e edita o cadastro
pub const PEP: &[&str] = &["Médico"]; // fila e prontuário (só o próprio)
pub const CONFIGURACOES: &[&str] = &["Admin"]; // acessos, funções, médicos
pub const FINANCEIRO: &[&str] = &["Gerente"]; // caixa e repasses (Admin entra pelo pode())
pub const CHAMADOS: &[&str] = &["Chamados", "Recepcionista"]; // tela de chamados (Admin entra pelo pode())

// ≈ request.user já com os grupos carregados
#[derive(Debug)]
pub struct Usuario {
    pub nome: String,           // login (username): é o que as checagens comparam
    pub funcoes: Vec<String>,
    pub pessoa: Option<String>, // nome da pessoa (Perfil), só para mostrar
    pub chamada_ativa: bool,    // vem de Clinica.chamada_ativa (controla apenas se o item Chamados aparece na barra lateral)
    pub clinica_nome: Option<String>, // nome salvo da clínica (aparece após a logo; None = só "MedFlow")
    pub duracao_padrao: i32,    // tempo padrão da consulta em minutos (ex.: 30)
    pub dias_atendimento: String, // CSV ISO 1..7 (ex.: "1,2,3,4,5")
}

impl Usuario {
    // ≈ user.groups.filter(name__in=area).exists()
    // Admin abre todas as áreas (≈ is_superuser); os outros precisam de uma função da lista
    pub fn pode(&self, area: &[&str]) -> bool {
        self.admin() || self.funcoes.iter().any(|f| area.contains(&f.as_str()))
    }
    pub fn admin(&self) -> bool { self.funcoes.iter().any(|f| f == "Admin") }
    // a função Médico em si (sem o "Admin vê tudo"): reimprimir receita é só do médico
    pub fn e_medico(&self) -> bool { self.funcoes.iter().any(|f| f == "Médico") }

    // atalhos para os templates (menu lateral e botões): só escondem links, quem barra é a view
    pub fn ve_agenda(&self) -> bool { self.pode(AGENDA) }
    pub fn ve_pacientes(&self) -> bool { self.pode(PACIENTES) }
    pub fn recepcao(&self) -> bool { self.pode(RECEPCAO) }
    pub fn ve_pep(&self) -> bool { self.pode(PEP) }
    pub fn ve_configuracoes(&self) -> bool { self.pode(CONFIGURACOES) }
    pub fn ve_financeiro(&self) -> bool { self.pode(FINANCEIRO) }
    pub fn ve_chamados(&self) -> bool { self.pode(CHAMADOS) }
    // só tem a função Chamados (modo TV, sem barra lateral)
    pub fn so_chamados(&self) -> bool { self.funcoes.len() == 1 && self.funcoes[0] == "Chamados" }

    // primeira área que a pessoa pode abrir: usada depois do login e quando o acesso é negado
    // médico começa no PEP (mesmo que também seja recepção/gerente); Admin sem médico ligado começa na recepção
    pub fn inicio(&self) -> &'static str {
        if self.e_medico() {
            "/medico/"
        } else if self.pode(AGENDA) {
            "/recepcao/"
        } else if self.pode(PACIENTES) {
            "/recepcao/pacientes/"
        } else if self.pode(CONFIGURACOES) {
            "/controle/"
        } else if self.pode(CHAMADOS) {
            "/recepcao/chamados/"
        } else {
            "/sair/" // sem função nenhuma (ou sem login): volta para o login
        }
    }
}

// os templates continuam usando {{ usuario }} para mostrar o nome
impl std::fmt::Display for Usuario {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.pessoa.as_deref().unwrap_or(&self.nome)) // sem Perfil, mostra o login
    }
}

// registro único salvo da clínica (None = ainda não foi cadastrado em Configurações → Clínica)
pub async fn clinica_salva(db: &Database) -> cot::Result<Option<Clinica>> {
    Ok(Clinica::objects().all(db).await?.into_iter().next())
}

// carrega o registro único da clínica (ou valores padrão se ainda não foi salvo)
pub async fn clinica_atual(db: &Database) -> cot::Result<Clinica> {
    Ok(clinica_salva(db).await?.unwrap_or_else(Clinica::padrao))
}

pub fn nome_exibicao_clinica(clinica: Option<&Clinica>) -> Option<String> {
    clinica
        .map(|c| c.nome.trim())
        .filter(|n| !n.is_empty() && *n != "MedFlow")
        .map(|n| n.to_string())
}

// o usuário logado e as funções dele (sem login = sem funções, então não pode nada)
pub async fn usuario(auth: &Auth, db: &Database) -> cot::Result<Usuario> {
    let salva = clinica_salva(db).await?;
    let clinica_cfg = salva.clone().unwrap_or_else(Clinica::padrao);
    let chamada_ativa = clinica_cfg.chamada_ativa;
    let clinica_nome = nome_exibicao_clinica(salva.as_ref());
    let duracao_padrao = clinica_cfg.tempo_atendimento_min();
    let dias_atendimento = clinica_cfg.dias_ativos_csv();
    let user = auth.user();
    if !user.is_authenticated() {
        return Ok(Usuario { nome: String::new(), funcoes: vec![], pessoa: None, chamada_ativa, clinica_nome, duracao_padrao, dias_atendimento });
    }
    let nome = user.username().unwrap_or_default().to_string();
    let funcoes = funcoes_de(db, &nome).await?;
    let login = nome.clone();
    let pessoa = query!(Perfil, $usuario == login).get(db).await?.map(|p| p.nome);
    Ok(Usuario { nome, funcoes, pessoa, chamada_ativa, clinica_nome, duracao_padrao, dias_atendimento })
}

pub async fn funcoes_de(db: &Database, nome: &str) -> cot::Result<Vec<String>> {
    let nome = nome.to_string();
    Ok(query!(Funcao, $usuario == nome).all(db).await?.into_iter().map(|f| f.nome).collect())
}

// acesso negado: manda para a área da pessoa (≈ redirect_to_login do @user_passes_test)
pub fn negado(u: &Usuario) -> cot::Result<Response> {
    Redirect::new(u.inicio()).into_response()
}

// o Medico ligado a este login (≈ request.user.medico). None = não é médico ou não foi ligado
pub async fn medico_logado(u: &Usuario, db: &Database) -> cot::Result<Option<Medico>> {
    if !u.pode(PEP) {
        return Ok(None);
    }
    let nome = Some(u.nome.clone());
    Ok(query!(Medico, $usuario == nome).get(db).await?)
}

// pode escrever SOAP/receita ou mudar o status desta consulta? só o médico dela
pub async fn e_medico_da_consulta(u: &Usuario, db: &Database, agendamento: &Agendamento) -> cot::Result<bool> {
    Ok(medico_logado(u, db).await?.is_some_and(|m| agendamento.medico.primary_key() == &m.id))
}

// ================= TEMPO REAL (SSE) =================
// Canal em memória (≈ Redis pub/sub + Django Channels, mas para 1 processo sem serviço externo).
// Envia só um "cutucão" sem dados de paciente; cada aba busca o próprio estado autorizado.
fn canal_agenda() -> &'static broadcast::Sender<()> {
    static CANAL: OnceLock<broadcast::Sender<()>> = OnceLock::new();
    CANAL.get_or_init(|| {
        let (tx, _rx) = broadcast::channel(64);
        tx
    })
}

pub fn avisar_agenda() {
    let _ = canal_agenda().send(());
}

pub fn ouvir_agenda() -> broadcast::Receiver<()> {
    canal_agenda().subscribe()
}
