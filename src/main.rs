mod documentos;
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
use cot::router::method::{get, post};
use cot::static_files::StaticFilesMiddleware;
use cot::session::db::SessionApp;
use cot::{App, AppBuilder, Project};

struct ProjetoPilotoApp;

impl App for ProjetoPilotoApp {
    fn name(&self) -> &'static str {
        env!("CARGO_CRATE_NAME")
    }

    fn migrations(&self) -> Vec<Box<SyncDynMigration>> {
        cot::db::migrations::wrap_migrations(migrations::MIGRATIONS)
    }

    fn router(&self) -> Router {
    Router::with_urls([
        Route::with_handler_and_name("/", get(views::auth::login_page).post(views::auth::login_submit), "login"),
        Route::with_handler_and_name("/cadastro/", get(views::auth::cadastro_page).post(views::auth::cadastro_submit), "cadastro"),
        Route::with_handler_and_name("/controle/", views::controle::painel, "controle"),
        Route::with_handler_and_name("/controle/acessos/", get(views::controle::acessos_page).post(views::controle::acessos_submit), "acessos"),
        Route::with_handler_and_name("/controle/medicos/", views::controle::medicos_page, "medicos"),
        Route::with_handler_and_name("/medico/{codigo}/", views::medico::pep, "pep"),
        Route::with_handler_and_name("/medico/prontuario/{codigo}/", post(views::medico::salvar_prontuario), "salvar_prontuario"),
        Route::with_handler_and_name("/medico/receita/{codigo}/", post(views::medico::emitir_receita), "emitir_receita"),
        Route::with_handler_and_name("/medico/consulta/{codigo}/receita/", views::medico::documento_receita, "documento_receita"),
        Route::with_handler_and_name("/gestao/", views::gestao::painel, "gestao"),
        Route::with_handler_and_name("/gestao/pacientes/", get(views::gestao::pacientes_page).post(views::gestao::pacientes_submit), "pacientes"),
        Route::with_handler_and_name("/gestao/pacientes/{codigo}/", get(views::gestao::editar_paciente).post(views::gestao::editar_submit), "editar_paciente"),
        Route::with_handler_and_name("/gestao/pacientes/{codigo}/ficha/", views::gestao::ficha_paciente, "ficha_paciente"),
        Route::with_handler_and_name("/gestao/agendamentos/", get(views::gestao::agendamentos_page).post(views::gestao::agendamentos_submit), "agendamentos"),
        Route::with_handler_and_name("/gestao/agendamentos/{codigo}/", get(views::gestao::editar_agendamento).post(views::gestao::editar_agendamento_submit), "editar_agendamento"),
        Route::with_handler_and_name("/gestao/agendamentos/{codigo}/status/", post(views::gestao::mudar_status), "status_agendamento"),
        Route::with_handler_and_name("/medico/", views::medico::painel, "medico"),
        Route::with_handler_and_name("/paciente/", views::paciente::painel, "paciente"),
        Route::with_handler_and_name("/sair/", views::auth::sair, "sair"),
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
