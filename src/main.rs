mod models; // import * from models
mod views; // import * from views 
mod migrations;

use cot::auth::db::DatabaseUserApp;
use cot::cli::CliMetadata;
use cot::db::migrations::SyncDynMigration;
use cot::middleware::{
    AuthMiddleware, LiveReloadMiddleware, SessionMiddleware, TrailingSlashMiddleware,
};
use cot::project::{MiddlewareContext, RegisterAppsContext, RootHandler, RootHandlerBuilder};
use cot::router::{Route, Router};
use cot::router::method::get;
use cot::static_files::{StaticFile, StaticFilesMiddleware};
use cot::session::db::SessionApp;
use cot::{App, AppBuilder, Project, static_files};

struct ProjetoPilotoApp;

impl App for ProjetoPilotoApp {
    fn name(&self) -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn migrations(&self) -> Vec<Box<SyncDynMigration>> {
        cot::db::migrations::wrap_migrations(migrations::MIGRATIONS)
    }


    fn static_files(&self) -> Vec<StaticFile> {
        static_files!("css/main.css")
    }

    fn router(&self) -> Router {
    Router::with_urls([
        Route::with_handler_and_name("/", get(views::auth::login_page).post(views::auth::login_submit), "login"),
        Route::with_handler_and_name("/cadastro/", get(views::auth::cadastro_page).post(views::auth::cadastro_submit), "cadastro"),
        Route::with_handler_and_name("/controle/", views::controle::painel, "controle"),
        Route::with_handler_and_name("/gestao/", views::gestao::painel, "gestao"),
        Route::with_handler_and_name("/medico/", views::medico::painel, "medico"),
        Route::with_handler_and_name("/paciente/", views::paciente::painel, "paciente"),
        Route::with_handler_and_name("/usuarios/", views::usuarios, "usuarios"),
    ])
    }

}

struct ProjetoPilotoProject;

impl Project for ProjetoPilotoProject {
    fn cli_metadata(&self) -> CliMetadata {
        cot::cli::metadata!()
    }

    fn register_apps(&self, apps: &mut AppBuilder, _context: &RegisterAppsContext) {
        apps.register_with_views(ProjetoPilotoApp, "");
        apps.register(DatabaseUserApp::new());
        apps.register(SessionApp::new());
    }

    fn middlewares(
        &self,
        handler: RootHandlerBuilder,
        context: &MiddlewareContext,
    ) -> RootHandler {
        handler
            .middleware(StaticFilesMiddleware::from_context(context))
            .middleware(AuthMiddleware::new())
            .middleware(SessionMiddleware::from_context(context))
            .middleware(LiveReloadMiddleware::from_context(context))
            .middleware(TrailingSlashMiddleware::from_context(context))
            .build()
    }
}


#[cot::main]
fn main() -> impl Project {
    ProjetoPilotoProject
}
