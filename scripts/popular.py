"""Popula o banco do MedFlow com dados de teste (agendamentos, triagens, SOAP, receitas, logins).
Uso: v/bin/python popular.py data/db.sqlite3   (rodar uma vez; ele apaga agendamentos antigos antes)"""

import random
import sqlite3
import sys
import uuid
from datetime import date, datetime, timedelta, time
from argon2 import PasswordHasher

random.seed(2026)
db = sqlite3.connect(sys.argv[1])
db.execute("PRAGMA foreign_keys=ON")
P = "projeto_piloto__"
U = lambda: str(uuid.uuid4())
F = lambda d: d.strftime("%Y-%m-%d %H:%M:%S")  # formato do sqlx para NaiveDateTime
HOJE = date(2026, 12, 19)
SENHA = "medflow123"
ph = PasswordHasher(time_cost=2, memory_cost=19456, parallelism=1)


def cpf_valido():
    while True:
        n = [random.randint(0, 9) for _ in range(9)]
        if len(set(n)) == 1:
            continue
        for k in (10, 11):
            r = sum(a * b for a, b in zip(n, range(k, 1, -1))) * 10 % 11
            n.append(r % 10)
        s = "".join(map(str, n))
        return f"{s[:3]}.{s[3:6]}.{s[6:9]}-{s[9:]}"


def celular():
    return f"({random.choice([11, 11, 11, 12, 13, 15, 16, 17, 19])}) 9{random.randint(6000, 9999)}-{random.randint(1000, 9999)}"


def fixo():
    return f"(11) {random.randint(2000, 5999)}-{random.randint(1000, 9999)}"


# ---- limpa o que é gerado (mantém pacientes, médicos e logins antigos)
for t in ("receita", "prontuario", "triagem", "agendamento"):
    db.execute(f"DELETE FROM {P}{t}")
# só os N primeiros pacientes e médicos (pelo id); os outros saem
N_PACIENTES, N_MEDICOS = 100, 10
db.execute(
    f"DELETE FROM {P}paciente WHERE id NOT IN (SELECT id FROM {P}paciente ORDER BY id LIMIT ?)",
    (N_PACIENTES,),
)
db.execute(
    f"DELETE FROM {P}medico WHERE id NOT IN (SELECT id FROM {P}medico ORDER BY id LIMIT ?)",
    (N_MEDICOS,),
)

# ---- completa pacientes e médicos
cpfs = {r[0] for r in db.execute(f"SELECT cpf FROM {P}paciente WHERE cpf IS NOT NULL")}
convenios = [
    "Unimed",
    "Amil",
    "Bradesco Saúde",
    "SulAmérica",
    "Porto Saúde",
    "Omint",
    "NotreDame Intermédica",
    "Prevent Senior",
    "Particular",
]
for pid, nome, cpf, email, conv in db.execute(
    f"SELECT id,nome,cpf,email,convenio FROM {P}paciente"
).fetchall():
    if cpf is None:
        cpf = cpf_valido()
        while cpf in cpfs:
            cpf = cpf_valido()
        cpfs.add(cpf)
    if email is None:
        base = nome.lower().split()
        tr = str.maketrans("áàâãéêíóôõúçü", "aaaaeeioooucu")
        email = f"{base[0]}.{base[-1]}{pid}@gmail.com".translate(tr)
    db.execute(
        f"UPDATE {P}paciente SET cpf=?, email=?, convenio=? WHERE id=?",
        (cpf, email, conv or random.choice(convenios), pid),
    )
for (mid,) in db.execute(f"SELECT id FROM {P}medico WHERE telefone=''").fetchall():
    db.execute(
        f"UPDATE {P}medico SET telefone=?, telefone2=? WHERE id=?",
        (celular(), fixo() if random.random() < 0.5 else None, mid),
    )

# ---- logins de teste (senha medflow123), um por função
medicos = db.execute(f"SELECT id,nome,usuario FROM {P}medico ORDER BY id").fetchall()
logins = [
    ("recepcao", "Ana Paula Ribeiro", ["Recepcionista"]),
    ("recepcao2", "Carla Mendes", ["Recepcionista"]),
    ("gerente", "Roberto Almeida", ["Gerente"]),
    ("tv", "Painel da Recepção", ["Chamados"]),
]
medicos_login = []
for mid, mnome, _ in medicos[:5]:
    user = "dr." + mnome.split()[1].lower().translate(
        str.maketrans("áéíóúãõç", "aeiouaoc")
    )
    logins.append((user, mnome, ["Médico"]))
    db.execute(f"UPDATE {P}medico SET usuario=? WHERE id=?", (user, mid))
    medicos_login.append(mid)
for user, nome, funcoes in logins:
    if db.execute(
        "SELECT 1 FROM cot__database_user WHERE username=?", (user,)
    ).fetchone():
        continue
    db.execute(
        "INSERT INTO cot__database_user(username,password) VALUES(?,?)",
        (user, ph.hash(SENHA)),
    )
    db.execute(
        f"INSERT INTO {P}perfil(codigo,usuario,nome) VALUES(?,?,?)", (U(), user, nome)
    )
    for f in funcoes:
        db.execute(
            f"INSERT INTO {P}funcao(codigo,usuario,nome) VALUES(?,?,?)", (U(), user, f)
        )

# ---- conteúdo clínico
CASOS = [  # queixa, S, O, A, P, CID, receitas
    (
        "Dor de cabeça há 3 dias",
        "Cefaleia frontal, pulsátil, piora com luz. Nega febre.",
        "BEG, PA normal, sem sinais meníngeos.",
        "Enxaqueca sem aura",
        "Analgesia, hidratação, diário da dor. Retorno em 30 dias.",
        "G43.0",
        [
            ("Dipirona 500 mg", "1 comprimido de 6/6 h se dor, por até 5 dias"),
            ("Naratriptana 2,5 mg", "1 comprimido no início da crise; máx. 2 por dia"),
        ],
    ),
    (
        "Pressão alta no aparelho de casa",
        "Refere PA 160x100 em casa. Assintomático.",
        "PA 150x95 mmHg, FC 78, ausculta normal.",
        "Hipertensão arterial sistêmica",
        "Iniciar anti-hipertensivo, dieta hipossódica, MAPA.",
        "I10",
        [("Losartana 50 mg", "1 comprimido de manhã, uso contínuo")],
    ),
    (
        "Tosse e febre",
        "Tosse produtiva há 5 dias, febre 38,5 °C.",
        "Estertores em base direita, Sat 95%.",
        "Pneumonia adquirida na comunidade",
        "Antibiótico, raio-X de controle em 10 dias.",
        "J18.9",
        [
            (
                "Amoxicilina + clavulanato 875/125 mg",
                "1 comprimido de 12/12 h por 7 dias",
            ),
            ("Paracetamol 750 mg", "1 comprimido de 8/8 h se febre"),
        ],
    ),
    (
        "Dor nas costas",
        "Lombalgia após esforço, sem irradiação.",
        "Contratura paravertebral, Lasègue negativo.",
        "Lombalgia mecânica",
        "Anti-inflamatório, fisioterapia, orientação postural.",
        "M54.5",
        [
            ("Ibuprofeno 600 mg", "1 comprimido de 8/8 h após refeições por 5 dias"),
            ("Ciclobenzaprina 5 mg", "1 comprimido à noite por 7 dias"),
        ],
    ),
    (
        "Retorno com exames",
        "Traz exames de rotina. Sem queixas.",
        "Exame físico sem alterações.",
        "Check-up sem alterações",
        "Manter hábitos, repetir exames em 1 ano.",
        "Z00.0",
        [],
    ),
    (
        "Glicemia alta",
        "Poliúria e polidipsia há 1 mês.",
        "Glicemia capilar 245 mg/dL, IMC 31.",
        "Diabetes mellitus tipo 2",
        "Metformina, dieta, atividade física, HbA1c em 3 meses.",
        "E11.9",
        [("Metformina 850 mg", "1 comprimido após almoço e jantar, uso contínuo")],
    ),
    (
        "Manchas na pele",
        "Lesões pruriginosas nos braços há 2 semanas.",
        "Placas eritematosas descamativas.",
        "Dermatite de contato",
        "Evitar agente irritante, corticoide tópico.",
        "L25.9",
        [
            ("Betametasona creme 0,1%", "Aplicar fina camada 2x ao dia por 10 dias"),
            ("Loratadina 10 mg", "1 comprimido ao dia por 10 dias"),
        ],
    ),
    (
        "Ansiedade e insônia",
        "Dificuldade para dormir, preocupação constante há 3 meses.",
        "Lúcido, ansioso, sem ideação suicida.",
        "Transtorno de ansiedade generalizada",
        "ISRS, psicoterapia, higiene do sono. Retorno em 4 semanas.",
        "F41.1",
        [("Sertralina 50 mg", "1 comprimido pela manhã, uso contínuo")],
    ),
    (
        "Dor de garganta",
        "Odinofagia e febre há 2 dias.",
        "Hiperemia e exsudato amigdaliano.",
        "Amigdalite bacteriana",
        "Antibiótico e sintomáticos.",
        "J03.9",
        [
            ("Amoxicilina 500 mg", "1 cápsula de 8/8 h por 10 dias"),
            ("Dipirona 1 g", "1 comprimido de 6/6 h se dor ou febre"),
        ],
    ),
    (
        "Ardência ao urinar",
        "Disúria e polaciúria há 2 dias.",
        "Afebril, Giordano negativo.",
        "Infecção do trato urinário baixa",
        "Antibiótico, hidratação, urocultura.",
        "N39.0",
        [("Nitrofurantoína 100 mg", "1 cápsula de 6/6 h por 7 dias")],
    ),
]
ALERGIAS = [
    "Nega",
    "Nega",
    "Nega",
    "Dipirona",
    "Penicilina",
    "AAS",
    "Frutos do mar",
    "Sulfa",
]
MEDICACOES = [
    "Nenhuma",
    "Nenhuma",
    "Losartana 50 mg",
    "Metformina 850 mg",
    "Levotiroxina 50 mcg",
    "Sinvastatina 20 mg",
    "Anticoncepcional oral",
]
OBS = [
    None,
    None,
    None,
    "Retorno",
    "Primeira consulta",
    "Trazer exames",
    "Encaixe",
    "Paciente pediu horário cedo",
]

pacientes = [r[0] for r in db.execute(f"SELECT id FROM {P}paciente")]
todos_medicos = [m[0] for m in medicos]
n = {"ag": 0, "tr": 0, "pr": 0, "rx": 0}


def triagem(ag, quando, caso, completa=True):
    risco = random.choices(["Normal", "Prioridade", "Urgente"], [80, 15, 5])[0]
    altura = random.randint(150, 192)
    v = [
        caso[0],
        f"{random.randint(105, 165)}x{random.randint(65, 100)}",
        str(random.randint(60, 105)),
        f"{random.uniform(36.0, 38.6):.1f}".replace(".", ","),
        str(random.randint(94, 99)),
        f"{random.uniform(52, 105):.1f}".replace(".", ","),
        f"{altura / 100:.2f}".replace(".", ","),
        random.choice(ALERGIAS),
        random.choice(MEDICACOES),
        risco,
    ]
    if not completa:  # triagem em andamento: só a queixa e a pressão
        v = v[:2] + [None] * 7 + [None]
    db.execute(
        f"INSERT INTO {P}triagem(codigo,agendamento,queixa,pressao,frequencia,temperatura,saturacao,peso,altura,alergias,medicacoes,risco,atualizado_em) VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?)",
        (U(), ag, *v, F(quando)),
    )
    n["tr"] += 1


def prontuario(ag, quando, caso, receitas=True):
    db.execute(
        f"INSERT INTO {P}prontuario(codigo,agendamento,subjetivo,objetivo,avaliacao,plano,cid,atualizado_em) VALUES(?,?,?,?,?,?,?,?)",
        (U(), ag, *caso[1:6], F(quando)),
    )
    n["pr"] += 1
    if receitas:
        for med, pos in caso[6]:
            db.execute(
                f"INSERT INTO {P}receita(codigo,agendamento,medicamento,posologia,emitida_em) VALUES(?,?,?,?,?)",
                (U(), ag, med, pos, F(quando)),
            )
            n["rx"] += 1


def agendar(medico, quando, status):
    cur = db.execute(
        f"INSERT INTO {P}agendamento(paciente,medico,data_hora,observacao,status,duracao,codigo) VALUES(?,?,?,?,?,NULL,?)",
        (random.choice(pacientes), medico, F(quando), random.choice(OBS), status, U()),
    )
    n["ag"] += 1
    return cur.lastrowid


def horarios(dia, qtd):
    """qtd horários distintos de 30 em 30 min (8h–17h30, sábado só até 12h): sem sobreposição no mesmo médico"""
    fim = 8 if dia.weekday() == 5 else 20
    slots = sorted(random.sample(range(fim), min(qtd, fim)))
    return [datetime.combine(dia, time(8)) + timedelta(minutes=30 * s) for s in slots]


def consulta_passada(medico, quando):
    status = random.choices(["Atendido", "Faltou", "Cancelado"], [82, 10, 8])[0]
    ag = agendar(medico, quando, status)
    if status == "Atendido":
        caso = random.choice(CASOS)
        triagem(ag, quando + timedelta(minutes=5), caso)
        prontuario(ag, quando + timedelta(minutes=25), caso)


# passado (120 dias) e futuro (30 dias), sem domingos
for d in range(-120, 31):
    dia = HOJE + timedelta(days=d)
    if dia.weekday() == 6 or d == 0:
        continue
    do_dia = set(random.sample(todos_medicos, min(7, len(todos_medicos)))) | set(
        medicos_login
    )
    for medico in do_dia:
        for quando in horarios(dia, random.randint(2, 6)):
            if d < 0:
                consulta_passada(medico, quando)
            else:
                agendar(
                    medico,
                    quando,
                    random.choices(
                        ["Agendado", "Confirmado", "Cancelado"],
                        [60 if d > 2 else 20, 35 if d > 2 else 75, 5],
                    )[0],
                )

# hoje: o dia "andando", cada médico com login tem uma fila em todas as etapas
ORDEM_HOJE = [
    "Atendido",
    "Atendido",
    "Faltou",
    "Atendido",
    "Em Atendimento",
    "Solicitado à Recepção",
    "Em triagem",
    "Na recepção",
    "Confirmado",
    "Confirmado",
    "Agendado",
    "Cancelado",
]
for medico in medicos_login + [m for m in todos_medicos if m not in medicos_login]:
    for status, quando in zip(
        ORDEM_HOJE,
        [
            datetime.combine(HOJE, time(7, 30)) + timedelta(minutes=30 * i)
            for i in range(len(ORDEM_HOJE))
        ],
    ):
        if medico not in medicos_login and status in (
            "Em Atendimento",
            "Solicitado à Recepção",
        ):
            status = "Na recepção"  # um chamado por médico com login já basta para a tela de Chamados
        ag = agendar(medico, quando, status)
        caso = random.choice(CASOS)
        if status in ("Atendido", "Em Atendimento", "Solicitado à Recepção"):
            triagem(ag, quando, caso)
        elif status == "Em triagem":
            triagem(ag, quando, caso, completa=False)
        if status == "Atendido":
            prontuario(ag, quando + timedelta(minutes=20), caso)
        elif status == "Em Atendimento":
            prontuario(
                ag, quando + timedelta(minutes=10), caso, receitas=False
            )  # SOAP em andamento

db.commit()
assert (
    db.execute(
        f"""SELECT COUNT(*) FROM {P}agendamento a JOIN {P}agendamento b ON a.medico=b.medico AND a.data_hora=b.data_hora AND a.id<b.id"""
    ).fetchone()[0]
    == 0
)
print(n, "| logins:", ", ".join(u for u, _, _ in logins), f"(senha {SENHA})")
