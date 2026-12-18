use cot::auth::Auth;
use cot::db::{Database, query};
use cot::response::{IntoResponse, Redirect, Response};
use crate::models::{Agendamento, Funcao, Medico, Paciente, Perfil};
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

// o usuário logado e as funções dele (sem login = sem funções, então não pode nada)
pub async fn usuario(auth: &Auth, db: &Database) -> cot::Result<Usuario> {
    let user = auth.user();
    if !user.is_authenticated() {
        return Ok(Usuario { nome: String::new(), funcoes: vec![], pessoa: None });
    }
    let nome = user.username().unwrap_or_default().to_string();
    let funcoes = funcoes_de(db, &nome).await?;
    let login = nome.clone();
    let pessoa = query!(Perfil, $usuario == login).get(db).await?.map(|p| p.nome);
    Ok(Usuario { nome, funcoes, pessoa })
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

// "paciente seu": tem algum agendamento não cancelado com esse médico (≈ ManyToMany through=Agendamento)
pub async fn atende(db: &Database, medico: &Medico, paciente: &Paciente) -> cot::Result<bool> {
    let dele = query!(Agendamento, $paciente == paciente && $medico == medico).all(db).await?;
    Ok(dele.iter().any(|a| a.status != "Cancelado"))
}

// pode escrever SOAP/receita ou mudar o status desta consulta? só o médico dela
pub async fn e_medico_da_consulta(u: &Usuario, db: &Database, agendamento: &Agendamento) -> cot::Result<bool> {
    Ok(medico_logado(u, db).await?.is_some_and(|m| agendamento.medico.primary_key() == &m.id))
}
