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

impl Paciente {
    // "34 anos, 2 meses e 5 dias" (partes zeradas somem); None sem data de nascimento.
    // Usado nos templates no lugar da data: {% if let Some(i) = p.idade() %}
    pub fn idade(&self) -> Option<String> {
        let (anos, meses, dias) = idade_em(self.nascimento?, chrono::Local::now().date_naive());
        let partes: Vec<String> = [(anos, "ano", "anos"), (meses, "mês", "meses"), (dias, "dia", "dias")]
            .into_iter()
            .filter(|(n, _, _)| *n > 0)
            .map(|(n, um, varios)| format!("{n} {}", if n == 1 { um } else { varios }))
            .collect();
        Some(match partes.as_slice() {
            [] => "0 dias".into(),
            [a] => a.clone(),
            [a, b] => format!("{a} e {b}"),
            [a, b, c] => format!("{a}, {b} e {c}"),
            _ => unreachable!(),
        })
    }
}

// ≈ clientes/utils.py do sistemasg_white: guarda o telefone sempre no mesmo formato.
// Só os dígitos; tira o 55 do Brasil; 11 → (11) 98765-4321, 10 → (11) 3456-7890, 9 → 98765-4321, 8 → 3456-7890.
// Fora disso, grava como veio (sem espaços nas pontas).
pub fn normalizar_telefone(telefone: &str) -> String {
    let mut d: String = telefone.chars().filter(|c| c.is_ascii_digit()).collect();
    if (d.len() == 12 || d.len() == 13) && d.starts_with("55") {
        d.drain(..2); // ≈ d = d[2:]
    }
    match d.len() {
        11 => format!("({}) {}-{}", &d[..2], &d[2..7], &d[7..]),
        10 => format!("({}) {}-{}", &d[..2], &d[2..6], &d[6..]),
        9 => format!("{}-{}", &d[..5], &d[5..]),
        8 => format!("{}-{}", &d[..4], &d[4..]),
        _ => telefone.trim().to_string(),
    }
}

// CPF sempre como 000.000.000-00, ou Err com a mensagem para mostrar na tela (≈ clean_cpf com ValidationError).
// Confere os 2 dígitos verificadores: cada um é (soma dos dígitos anteriores × pesos 10..2 ou 11..2) × 10 % 11, e 10 vira 0.
pub fn normalizar_cpf(cpf: &str) -> Result<String, &'static str> {
    let d: Vec<u32> = cpf.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 11 {
        return Err("CPF deve ter 11 dígitos.");
    }
    if d.iter().all(|&x| x == d[0]) {
        return Err("CPF inválido."); // 111.111.111-11 passa na conta, mas não existe
    }
    let verificador = |n: usize| {
        let soma: u32 = d[..n].iter().zip((2..=n as u32 + 1).rev()).map(|(x, peso)| x * peso).sum();
        soma * 10 % 11 % 10 // resto 10 vira 0
    };
    if verificador(9) != d[9] || verificador(10) != d[10] {
        return Err("CPF inválido: os dígitos verificadores não conferem.");
    }
    let t: String = d.iter().map(|x| char::from_digit(*x, 10).unwrap()).collect();
    Ok(format!("{}.{}.{}-{}", &t[..3], &t[3..6], &t[6..9], &t[9..]))
}

// idade em (anos, meses, dias) completos, como se conta na mão:
// se o dia ainda não chegou, "pega emprestado" os dias do mês anterior; se o mês não chegou, 12 meses
pub fn idade_em(nascimento: chrono::NaiveDate, hoje: chrono::NaiveDate) -> (i32, i32, i32) {
    use chrono::Datelike;
    let mut anos = hoje.year() - nascimento.year();
    let mut meses = hoje.month() as i32 - nascimento.month() as i32;
    let mut dias = hoje.day() as i32 - nascimento.day() as i32;
    if dias < 0 {
        meses -= 1;
        let ultimo_do_mes_anterior = hoje.with_day(1).unwrap() - chrono::Duration::days(1);
        // o que falta para fechar o mês anterior (0 se ele é mais curto que o dia do nascimento) + os dias deste mês
        dias = (ultimo_do_mes_anterior.day() as i32 - nascimento.day() as i32).max(0) + hoje.day() as i32;
    }
    if meses < 0 {
        anos -= 1;
        meses += 12;
    }
    (anos, meses, dias)
}

// texto para comparar na busca: minúsculo e sem acento ("João" → "joao"), ≈ Lower(Unaccent()) do Postgres no Django
pub fn sem_acento(texto: &str) -> String {
    texto
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            outro => outro,
        })
        .collect()
}

#[cfg(test)]
mod testes {
    use super::{idade_em, normalizar_cpf, normalizar_telefone, sem_acento};

    #[test]
    fn tira_acento() {
        assert_eq!(sem_acento("João da Conceição"), "joao da conceicao");
        assert_eq!(sem_acento("ÂNGELA Lúcia"), "angela lucia");
    }

    #[test]
    fn padroniza_telefone() {
        assert_eq!(normalizar_telefone("11987654321"), "(11) 98765-4321");
        assert_eq!(normalizar_telefone("+55 (11) 98765-4321"), "(11) 98765-4321");
        assert_eq!(normalizar_telefone("1134567890"), "(11) 3456-7890");
        assert_eq!(normalizar_telefone("98765 4321"), "98765-4321");
        assert_eq!(normalizar_telefone("34567890"), "3456-7890");
        assert_eq!(normalizar_telefone(" 11 1898339928 "), "11 1898339928"); // 12 dígitos sem 55: fica como veio
    }

    #[test]
    fn confere_cpf() {
        assert_eq!(normalizar_cpf("52998224725"), Ok("529.982.247-25".into()));
        assert_eq!(normalizar_cpf("529.982.247-25"), Ok("529.982.247-25".into()));
        assert_eq!(normalizar_cpf("111.444.777-35"), Ok("111.444.777-35".into()));
        assert!(normalizar_cpf("529.982.247-24").is_err()); // último dígito errado
        assert!(normalizar_cpf("123.456.789-00").is_err());
        assert!(normalizar_cpf("111.111.111-11").is_err());
        assert!(normalizar_cpf("1234567").is_err());
    }

    fn d(a: i32, m: u32, dia: u32) -> chrono::NaiveDate { chrono::NaiveDate::from_ymd_opt(a, m, dia).unwrap() }

    #[test]
    fn calcula_idade() {
        assert_eq!(idade_em(d(1990, 5, 10), d(2026, 12, 18)), (36, 7, 8));
        assert_eq!(idade_em(d(1990, 12, 20), d(2026, 12, 18)), (35, 11, 28)); // aniversário ainda não chegou
        assert_eq!(idade_em(d(2026, 12, 18), d(2026, 12, 18)), (0, 0, 0));
        assert_eq!(idade_em(d(2024, 1, 31), d(2024, 3, 1)), (0, 1, 1)); // mês anterior (fev/2024) tem 29 dias
    }

    #[test]
    fn maquina_de_estados_status() {
        use super::{pode_ir_para, pode_ir_para_com_chamada, formatar_duracao};
        // fluxo normal sem triagem (triagem é opcional)
        assert!(pode_ir_para("Agendado", "Confirmado"));
        assert!(pode_ir_para("Confirmado", "Na recepção"));
        assert!(pode_ir_para("Na recepção", "Solicitado à Recepção"));
        assert!(pode_ir_para("Solicitado à Recepção", "Em Atendimento"));
        assert!(pode_ir_para("Em Atendimento", "Atendido"));
        // pulos proibidos
        assert!(!pode_ir_para("Agendado", "Atendido"));
        assert!(!pode_ir_para("Confirmado", "Atendido"));
        assert!(!pode_ir_para("Na recepção", "Atendido"));
        assert!(!pode_ir_para("Agendado", "Solicitado à Recepção"));
        assert!(!pode_ir_para("Confirmado", "Solicitado à Recepção"));
        // com chamada desativada: Na recepção vai direto para Em Atendimento (sem Solicitado à Recepção)
        assert!(pode_ir_para_com_chamada("Na recepção", "Em Atendimento", false));
        assert!(!pode_ir_para_com_chamada("Na recepção", "Solicitado à Recepção", false));
        assert!(!pode_ir_para_com_chamada("Na recepção", "Em Atendimento", true));
        // Em triagem: só libera p/ Na recepção (ou Faltou/Cancelado); bloqueia contorno via Confirmado/Agendado
        assert!(pode_ir_para("Em triagem", "Na recepção"));
        assert!(!pode_ir_para("Em triagem", "Confirmado"));
        assert!(!pode_ir_para("Em triagem", "Agendado"));
        assert!(!pode_ir_para("Em triagem", "Solicitado à Recepção"));
        assert!(!pode_ir_para("Em triagem", "Em Atendimento"));
        assert!(!pode_ir_para("Em triagem", "Atendido"));
        // Atendido é final
        assert!(!pode_ir_para("Atendido", "Agendado"));
        assert!(!pode_ir_para("Atendido", "Na recepção"));
        // formatação da duração
        assert_eq!(formatar_duracao(45), "45 s");
        assert_eq!(formatar_duracao(754), "12 min 34 s");
        assert_eq!(formatar_duracao(3900), "1 h 05 min");
    }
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
    pub usuario: Option<String>, // username do login desse médico (≈ OneToOneField(User))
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
    // cronômetro do atendimento (iniciado ao entrar em "Em Atendimento" e fechado ao marcar "Atendido")
    pub atendimento_inicio: Option<chrono::NaiveDateTime>,
    pub atendimento_fim: Option<chrono::NaiveDateTime>,
}

pub const DURACAO_PADRAO: i32 = 30;

pub fn formatar_duracao(segundos: i64) -> String {
    let s = segundos.max(0);
    let horas = s / 3600;
    let mins = (s % 3600) / 60;
    let segs = s % 60;
    if horas > 0 {
        format!("{horas} h {mins:02} min")
    } else if mins > 0 {
        format!("{mins} min {segs:02} s")
    } else {
        format!("{segs} s")
    }
}

pub fn tempo_entre(inicio: Option<chrono::NaiveDateTime>, fim: Option<chrono::NaiveDateTime>) -> Option<String> {
    let (Some(i), Some(f)) = (inicio, fim) else { return None };
    Some(formatar_duracao((f - i).num_seconds()))
}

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
    "Na recepção",
    "Em triagem",
    "Solicitado à Recepção",
    "Em Atendimento",
    "Atendido",
    "Faltou",
    "Cancelado",
];

/// Transições permitidas de status (máquina de estados).
/// Triagem é opcional: `Confirmado`/`Na recepção` podem seguir sem passar por `Em triagem`.
/// Se entrar em `Em triagem`, só sai para `Na recepção` (liberar p/ médico), `Faltou` ou `Cancelado`.
/// `Atendido` é estado final (travado).
/// Quando `chamada_ativa` é `false` (Chamados desativado na Clínica), `Na recepção` vai direto para `Em Atendimento`.
pub fn transicoes_de_com_chamada(atual: &str, chamada_ativa: bool) -> &'static [&'static str] {
    match (atual, chamada_ativa) {
        ("Agendado", _) => &["Confirmado", "Na recepção", "Em triagem", "Faltou", "Cancelado"],
        ("Confirmado", _) => &["Na recepção", "Em triagem", "Agendado", "Faltou", "Cancelado"],
        ("Na recepção", true) => &["Solicitado à Recepção", "Em triagem", "Confirmado", "Faltou", "Cancelado"],
        ("Na recepção", false) => &["Em Atendimento", "Em triagem", "Confirmado", "Faltou", "Cancelado"],
        ("Em triagem", _) => &["Na recepção", "Faltou", "Cancelado"],
        ("Solicitado à Recepção", _) => &["Em Atendimento", "Na recepção", "Atendido", "Faltou", "Cancelado"],
        ("Em Atendimento", _) => &["Atendido", "Na recepção"],
        ("Atendido", _) => &[],
        ("Faltou" | "Cancelado", _) => &["Agendado"],
        _ => &[],
    }
}

pub fn pode_ir_para_com_chamada(atual: &str, novo: &str, chamada_ativa: bool) -> bool {
    atual == novo || transicoes_de_com_chamada(atual, chamada_ativa).contains(&novo)
}

#[cfg(test)]
pub fn pode_ir_para(atual: &str, novo: &str) -> bool {
    pode_ir_para_com_chamada(atual, novo, true)
}

// ≈ triagem de uma consulta (uma por Agendamento; todos os campos são opcionais)
#[model]
#[derive(Debug)]
pub struct Triagem {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String, // aleatório (UUID v4), como nos outros models
    pub agendamento: ForeignKey<Agendamento>,
    pub queixa: Option<String>,
    pub pressao: Option<String>,     // ex.: "120/80"
    pub frequencia: Option<String>,  // FC em bpm
    pub temperatura: Option<String>, // °C
    pub saturacao: Option<String>,   // SpO2 %
    pub peso: Option<String>,        // kg
    pub altura: Option<String>,      // cm ou m
    pub alergias: Option<String>,
    pub medicacoes: Option<String>,
    pub risco: Option<String>,       // um dos valores de RISCO abaixo
    pub atualizado_em: chrono::NaiveDateTime,
}

// ≈ choices=[...] do Django para classificação de risco
pub const RISCO: [&str; 3] = ["Normal", "Prioridade", "Urgente"];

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
// ≈ user.groups do Django: uma linha por (usuário, função). Quem tem 3 funções tem 3 linhas.
// O Cot 0.8 não tem ManyToManyField, então esta é a tabela intermediária.
#[model]
#[derive(Debug)]
pub struct Funcao {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String,  // aleatório (UUID v4), como nos outros models
    pub usuario: String, // username do DatabaseUser
    pub nome: String,    // "Admin", "Gerente", "Recepcionista" ou "Médico" (ver src/views.rs)
}

// ≈ Profile do Django (OneToOne com User): o nome da pessoa, que o DatabaseUser do Cot não tem.
// Login (`usuario`) é o que se digita para entrar; `nome` é como a pessoa se chama.
#[model]
#[derive(Debug)]
pub struct Perfil {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String,  // aleatório (UUID v4), como nos outros models
    pub usuario: String, // username do DatabaseUser
    pub nome: String,
}

// Cadastro único da clínica (configurações gerais + opção de desativar a chamada de pacientes).
#[model]
#[derive(Debug, Clone)]
pub struct Clinica {
    #[model(primary_key)]
    pub id: Auto<i64>,
    pub codigo: String,
    pub nome: String,
    pub cnpj: Option<String>,
    pub telefone: Option<String>,
    pub email: Option<String>,
    pub endereco: Option<String>,
    pub chamada_ativa: bool,
}

impl Clinica {
    // valores padrão exibidos antes do primeiro salvamento em Configurações → Clínica
    pub fn padrao() -> Self {
        Self {
            id: Auto::auto(),
            codigo: String::new(),
            nome: "MedFlow".into(),
            cnpj: None,
            telefone: None,
            email: None,
            endereco: None,
            chamada_ativa: true,
        }
    }
}
