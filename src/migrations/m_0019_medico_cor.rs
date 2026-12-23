//! Adiciona `cor` (opcional, "#rrggbb") em `projeto_piloto__medico`: cor do médico no calendário.
//! Gerado pelo cot CLI 0.8.0 em 2026-12-23 (bloco falso remove_model de projeto_piloto__usuario apagado).

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;
impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "projeto_piloto";
    const MIGRATION_NAME: &'static str = "m_0019_medico_cor";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[
        ::cot::db::migrations::MigrationDependency::migration(
            "projeto_piloto",
            "m_0018_pagamento",
        ),
        ::cot::db::migrations::MigrationDependency::model(
            <crate::models::Medico as ::cot::db::Model>::APP_NAME,
            <crate::models::Medico as ::cot::db::Model>::TABLE_NAME,
        ),
    ];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::add_field()
            .table_name(::cot::db::Identifier::new("projeto_piloto__medico"))
            .field(
                ::cot::db::migrations::Field::new(
                        ::cot::db::Identifier::new("cor"),
                        <Option<String> as ::cot::db::DatabaseField>::TYPE,
                    )
                    .set_null(<Option<String> as ::cot::db::DatabaseField>::NULLABLE),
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
    pub cor: Option<String>,
}
