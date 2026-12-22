//! Configuração geral da agenda em `projeto_piloto__clinica`:
//! `duracao_padrao` (tempo padrão da consulta em minutos) e `dias_atendimento` (CSV ISO 1..7).

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;
impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "projeto_piloto";
    const MIGRATION_NAME: &'static str = "m_0015_clinica_agenda_config";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[
        ::cot::db::migrations::MigrationDependency::migration(
            "projeto_piloto",
            "m_0014_medico_telefone_obrigatorio",
        ),
    ];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::add_field()
            .table_name(::cot::db::Identifier::new("projeto_piloto__clinica"))
            .field(
                ::cot::db::migrations::Field::new(
                        ::cot::db::Identifier::new("duracao_padrao"),
                        <Option<i32> as ::cot::db::DatabaseField>::TYPE,
                    )
                    .set_null(<Option<i32> as ::cot::db::DatabaseField>::NULLABLE),
            )
            .build(),
        ::cot::db::migrations::Operation::add_field()
            .table_name(::cot::db::Identifier::new("projeto_piloto__clinica"))
            .field(
                ::cot::db::migrations::Field::new(
                        ::cot::db::Identifier::new("dias_atendimento"),
                        <Option<String> as ::cot::db::DatabaseField>::TYPE,
                    )
                    .set_null(<Option<String> as ::cot::db::DatabaseField>::NULLABLE),
            )
            .build(),
    ];
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _Clinica {
    #[model(primary_key)]
    pub id: cot::db::Auto<i64>,
    pub codigo: String,
    pub nome: String,
    pub cnpj: Option<String>,
    pub telefone: Option<String>,
    pub email: Option<String>,
    pub endereco: Option<String>,
    pub chamada_ativa: bool,
    pub duracao_padrao: Option<i32>,
    pub dias_atendimento: Option<String>,
}
