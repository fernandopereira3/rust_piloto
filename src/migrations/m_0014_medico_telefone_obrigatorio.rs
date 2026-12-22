//! Migração manual (Cot 0.8 ainda não gera alteração de nulabilidade automaticamente):
//! volta `projeto_piloto__medico.telefone` para `NOT NULL` (`String`), mantendo
//! `telefone2` opcional (`NULL`) e convertendo eventuais `NULL` em `''`.

#[::cot::db::migrations::migration_op]
async fn tornar_telefone_obrigatorio(
    ctx: ::cot::db::migrations::MigrationContext<'_>,
) -> ::cot::db::Result<()> {
    ctx.db
        .raw(
            "ALTER TABLE \"projeto_piloto__medico\" ADD COLUMN \"telefone_novo\" text NOT NULL DEFAULT ''; \
             UPDATE \"projeto_piloto__medico\" SET \"telefone_novo\" = COALESCE(\"telefone\", ''); \
             ALTER TABLE \"projeto_piloto__medico\" DROP COLUMN \"telefone\"; \
             ALTER TABLE \"projeto_piloto__medico\" RENAME COLUMN \"telefone_novo\" TO \"telefone\";",
        )
        .await?;
    Ok(())
}

#[derive(Debug, Copy, Clone)]
pub(super) struct Migration;
impl ::cot::db::migrations::Migration for Migration {
    const APP_NAME: &'static str = "projeto_piloto";
    const MIGRATION_NAME: &'static str = "m_0014_medico_telefone_obrigatorio";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[
        ::cot::db::migrations::MigrationDependency::migration(
            "projeto_piloto",
            "m_0013_medico_telefone_opcional",
        ),
    ];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::custom(tornar_telefone_obrigatorio).build(),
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
}
