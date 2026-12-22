//! Migração manual (Cot 0.8 ainda não gera alteração de nulabilidade automaticamente):
//! transforma `projeto_piloto__medico.telefone` de `NOT NULL` para `NULL` (`Option<String>`),
//! preservando telefones preenchidos e convertendo strings vazias (`""`) para `NULL`.

#[::cot::db::migrations::migration_op]
async fn tornar_telefone_opcional(
    ctx: ::cot::db::migrations::MigrationContext<'_>,
) -> ::cot::db::Result<()> {
    ctx.db
        .raw(
            "ALTER TABLE \"projeto_piloto__medico\" ADD COLUMN \"telefone_novo\" text NULL; \
             UPDATE \"projeto_piloto__medico\" SET \"telefone_novo\" = NULLIF(\"telefone\", ''); \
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
    const MIGRATION_NAME: &'static str = "m_0013_medico_telefone_opcional";
    const DEPENDENCIES: &'static [::cot::db::migrations::MigrationDependency] = &[
        ::cot::db::migrations::MigrationDependency::migration(
            "projeto_piloto",
            "m_0012_auto_20261222_002557",
        ),
    ];
    const OPERATIONS: &'static [::cot::db::migrations::Operation] = &[
        ::cot::db::migrations::Operation::custom(tornar_telefone_opcional).build(),
    ];
}

#[derive(::core::fmt::Debug)]
#[::cot::db::model(model_type = "migration")]
struct _Medico {
    #[model(primary_key)]
    pub id: cot::db::Auto<i64>,
    pub codigo: String,
    pub nome: String,
    pub telefone: Option<String>,
    pub telefone2: Option<String>,
    pub especialidade: String,
    #[model(unique)]
    pub crm: String,
    pub usuario: Option<String>,
}
