//! Cria a tabela `projeto_piloto__pagamento` (cobrança da consulta registrada no check-in).

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;
impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "projeto_piloto";
    const MIGRATION_NAME: &'static str = "m_0018_pagamento";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[
        ::cot::db::migrations::MigrationDependency::migration(
            "projeto_piloto",
            "m_0017_convenio",
        ),
        ::cot::db::migrations::MigrationDependency::model(
            <crate::models::Agendamento as ::cot::db::Model>::APP_NAME,
            <crate::models::Agendamento as ::cot::db::Model>::TABLE_NAME,
        ),
    ];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::create_model()
            .table_name(::cot::db::Identifier::new("projeto_piloto__pagamento"))
            .fields(
                &[
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("id"),
                            <cot::db::Auto<i64> as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(
                            <cot::db::Auto<i64> as ::cot::db::DatabaseField>::NULLABLE,
                        )
                        .auto()
                        .primary_key(),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("codigo"),
                            <String as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(<String as ::cot::db::DatabaseField>::NULLABLE),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("agendamento"),
                            <cot::db::ForeignKey<crate::models::Agendamento> as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(
                            <cot::db::ForeignKey<crate::models::Agendamento> as ::cot::db::DatabaseField>::NULLABLE,
                        )
                        .foreign_key(
                            <crate::models::Agendamento as ::cot::db::Model>::TABLE_NAME,
                            <crate::models::Agendamento as ::cot::db::Model>::PRIMARY_KEY_NAME,
                            ::cot::db::ForeignKeyOnDeletePolicy::Restrict,
                            ::cot::db::ForeignKeyOnUpdatePolicy::Restrict,
                        ),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("modalidade"),
                            <String as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(<String as ::cot::db::DatabaseField>::NULLABLE),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("convenio"),
                            <Option<String> as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(
                            <Option<String> as ::cot::db::DatabaseField>::NULLABLE,
                        ),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("valor_centavos"),
                            <i64 as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(<i64 as ::cot::db::DatabaseField>::NULLABLE),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("forma_pagamento"),
                            <Option<String> as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(
                            <Option<String> as ::cot::db::DatabaseField>::NULLABLE,
                        ),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("status"),
                            <String as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(<String as ::cot::db::DatabaseField>::NULLABLE),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("pago_em"),
                            <Option<chrono::NaiveDateTime> as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(
                            <Option<chrono::NaiveDateTime> as ::cot::db::DatabaseField>::NULLABLE,
                        ),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("registrado_por"),
                            <String as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(<String as ::cot::db::DatabaseField>::NULLABLE),
                    ::cot::db::migrations::Field::new(
                            ::cot::db::Identifier::new("registrado_em"),
                            <chrono::NaiveDateTime as ::cot::db::DatabaseField>::TYPE,
                        )
                        .set_null(<chrono::NaiveDateTime as ::cot::db::DatabaseField>::NULLABLE),
                ],
            )
            .build(),
    ];
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _Pagamento {
    #[model(primary_key)]
    pub id: cot::db::Auto<i64>,
    pub codigo: String,
    pub agendamento: cot::db::ForeignKey<crate::models::Agendamento>,
    pub modalidade: String,
    pub convenio: Option<String>,
    pub valor_centavos: i64,
    pub forma_pagamento: Option<String>,
    pub status: String,
    pub pago_em: Option<chrono::NaiveDateTime>,
    pub registrado_por: String,
    pub registrado_em: chrono::NaiveDateTime,
}
