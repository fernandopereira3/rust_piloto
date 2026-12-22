//! Adiciona `valor_consulta_centavos` (opcional, em centavos) em `projeto_piloto__medico`,
//! permitindo configurar o valor da consulta por médico.

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;
impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "projeto_piloto";
    const MIGRATION_NAME: &'static str = "m_0016_medico_valor_consulta";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[
        ::cot::db::migrations::MigrationDependency::migration(
            "projeto_piloto",
            "m_0015_clinica_agenda_config",
        ),
    ];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::add_field()
            .table_name(::cot::db::Identifier::new("projeto_piloto__medico"))
            .field(
                ::cot::db::migrations::Field::new(
                        ::cot::db::Identifier::new("valor_consulta_centavos"),
                        <Option<i64> as ::cot::db::DatabaseField>::TYPE,
                    )
                    .set_null(<Option<i64> as ::cot::db::DatabaseField>::NULLABLE),
            )
            .build(),
    ];
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _Medico {
    #[model(primary_key)]
    pub id: cot::db::Auto<i64>,
    pub codigo: String,
    pub nome: String,
    pub telefone: String,
    pub telefone2: Option<String>,
    pub especialidade: String,
    #[model(unique)]
    pub crm: String,
    pub usuario: Option<String>,
    pub valor_consulta_centavos: Option<i64>,
}
