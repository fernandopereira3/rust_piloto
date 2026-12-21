"""Gera um XML de teste com os convênios do banco, seus pacientes e atendimentos.
Uso: python3 scripts/convenios_xml.py data/db.sqlite3 data/convenios-teste.xml"""

import sqlite3
import sys
import xml.etree.ElementTree as ET
from datetime import datetime

db = sqlite3.connect(sys.argv[1])
P = "projeto_piloto__"
raiz = ET.Element(
    "convenios",
    gerado_em=datetime.now().strftime("%Y-%m-%dT%H:%M:%S"),
    origem="MedFlow (dados de teste)",
)

for (conv,) in db.execute(
    f"SELECT DISTINCT convenio FROM {P}paciente WHERE convenio IS NOT NULL ORDER BY 1"
).fetchall():
    pacientes = db.execute(
        f"SELECT id,codigo,nome,cpf,nascimento,telefone,email FROM {P}paciente WHERE convenio=? ORDER BY nome",
        (conv,),
    ).fetchall()
    c = ET.SubElement(
        raiz, "convenio", nome=conv, particular=str(conv == "Particular").lower()
    )
    tot = ET.SubElement(c, "totais")
    contagem = {
        "pacientes": len(pacientes),
        "agendamentos": 0,
        "atendidos": 0,
        "faltas": 0,
        "cancelados": 0,
        "receitas": 0,
    }
    lista = ET.SubElement(c, "pacientes")
    for pid, codigo, nome, cpf, nasc, tel, email in pacientes:
        p = ET.SubElement(lista, "paciente", codigo=codigo)
        for tag, val in (
            ("nome", nome),
            ("cpf", cpf),
            ("nascimento", nasc),
            ("telefone", tel),
            ("email", email),
        ):
            ET.SubElement(p, tag).text = val or ""
        ats = ET.SubElement(p, "atendimentos")
        for acod, quando, status, mnome, crm, esp, cid, aval, nrx in db.execute(
            f"""
            SELECT a.codigo, a.data_hora, a.status, m.nome, m.crm, m.especialidade, pr.cid, pr.avaliacao,
                   (SELECT COUNT(*) FROM {P}receita r WHERE r.agendamento=a.id)
            FROM {P}agendamento a JOIN {P}medico m ON m.id=a.medico
            LEFT JOIN {P}prontuario pr ON pr.agendamento=a.id
            WHERE a.paciente=? ORDER BY a.data_hora""",
            (pid,),
        ):
            contagem["agendamentos"] += 1
            contagem["atendidos"] += status == "Atendido"
            contagem["faltas"] += status == "Faltou"
            contagem["cancelados"] += status == "Cancelado"
            contagem["receitas"] += nrx
            a = ET.SubElement(
                ats,
                "atendimento",
                codigo=acod,
                data_hora=quando.replace(" ", "T"),
                status=status,
            )
            ET.SubElement(a, "medico", crm=crm, especialidade=esp).text = mnome
            if cid:
                ET.SubElement(a, "diagnostico", cid=cid).text = aval
            if nrx:
                ET.SubElement(a, "receitas", quantidade=str(nrx))
    for k, v in contagem.items():
        tot.set(k, str(v))

ET.indent(raiz)
ET.ElementTree(raiz).write(sys.argv[2], encoding="utf-8", xml_declaration=True)
print(f"{len(raiz)} convênios -> {sys.argv[2]}")
