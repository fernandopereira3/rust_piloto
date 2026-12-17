use cot::db::{model, Auto, ForeignKey};


#[model]
#[derive(Debug, Clone)] // Clone: a agenda guarda uma cópia do paciente em cada linha
pub struct Paciente {
    #[model(primary_key)] // o campo id é gerado automaticamente pelo banco
    pub id: Auto<i64>,
    pub codigo: String, // aleatório (UUID v4): vai na URL no lugar do id
    pub nome: String,
    pub nascimento: Option<chrono::NaiveDate>,
    pub telefone: String,
    pub convenio: Option<String>,
    pub email: Option<String>,
    #[model(unique)] // o campo cpf é único no banco
    pub cpf: Option<String>,
}

#[model]
#[derive(Debug, Clone)] // Clone: a agenda guarda uma cópia do medico em cada linha
pub struct Medico {
    #[model(primary_key)] // o campo id é gerado automaticamente pelo banco
    pub id: Auto<i64>,
    pub codigo: String, // aleatório (UUID v4): vai no form no lugar do id
    pub nome: String,
    pub telefone: String,
    pub telefone2: Option<String>,
    pub especialidade: String, // campo especialidade é obrigatorio
    #[model(unique)]
    pub crm: String,
}

#[model]
#[derive(Debug)]
pub struct Agendamento {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String, // aleatório (UUID v4): vai na URL no lugar do id
    pub paciente: ForeignKey<Paciente>, // ≈ models.ForeignKey(Paciente)
    pub medico: ForeignKey<Medico>,
    pub data_hora: chrono::NaiveDateTime, // data + hora, sem fuso
    pub observacao: Option<String>,       // Option = pode ficar vazio
    pub status: String,                   // um dos valores de STATUS abaixo
    // minutos. Option porque a tabela já tinha linhas: o SQLite não deixa criar coluna
    // obrigatória sem valor padrão. None = DURACAO_PADRAO (só agendamentos antigos)
    pub duracao: Option<i32>,
}

pub const DURACAO_PADRAO: i32 = 30;

// ≈ métodos no model do Django (def fim(self): ...)
impl Agendamento {
    pub fn minutos(&self) -> i32 {
        self.duracao.unwrap_or(DURACAO_PADRAO)
    }

    // horário em que a consulta termina
    pub fn fim(&self) -> chrono::NaiveDateTime {
        self.data_hora + chrono::Duration::minutes(self.minutos().into())
    }
}

// ≈ choices=[...] do Django. O Cot 0.8 não guarda enum no banco, então é texto validado na view
pub const STATUS: [&str; 9] = [
    "Agendado",
    "Confirmado",
    "Aguardando",
    "Na recepção",
    "Solicitado à Recepção",
    "Em Atendimento",
    "Atendido",
    "Faltou",
    "Cancelado",
];

// ≈ a evolução SOAP de uma consulta (uma por Agendamento)
#[model]
#[derive(Debug)]
pub struct Prontuario {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String, // aleatório (UUID v4), como nos outros models
    pub agendamento: ForeignKey<Agendamento>,
    pub subjetivo: String,
    pub objetivo: String,
    pub avaliacao: String,
    pub plano: String,
    pub cid: String, // ex.: "I10 — Hipertensão essencial; R51 — Cefaleia"
    pub atualizado_em: chrono::NaiveDateTime,
}

// ≈ uma receita emitida numa consulta (pode haver várias por Agendamento)
#[model]
#[derive(Debug)]
pub struct Receita {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String, // aleatório (UUID v4), como nos outros models
    pub agendamento: ForeignKey<Agendamento>,
    pub medicamento: String,
    pub posologia: String,
    pub emitida_em: chrono::NaiveDateTime,
}