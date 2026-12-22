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
use cot::static_files::{StaticFile, StaticFilesMiddleware};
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

    fn static_files(&self) -> Vec<StaticFile> {
        cot::static_files!(
            "img/favicon.ico",
            "img/favicon.png",
            "img/favicon.svg",
            "img/icon.svg",
            "img/medflow-icon.png",
            "img/medflow-icon.svg",
            "img/medflow-logo-dark.png",
            "img/medflow-logo-dark.svg",
            "img/medflow-logo.png",
            "img/medflow-logo.svg",
        )
    }

    fn router(&self) -> Router {
    Router::with_urls([
        Route::with_handler_and_name("/", get(views::auth::login_page).post(views::auth::login_submit), "login"),
        Route::with_handler_and_name("/cadastro/", get(views::auth::cadastro_page).post(views::auth::cadastro_submit), "cadastro"),
        Route::with_handler_and_name("/senha/", get(views::auth::senha_page).post(views::auth::senha_submit), "senha"),
        Route::with_handler_and_name("/financeiro/", views::financeiro::painel, "financeiro"),
        Route::with_handler_and_name("/controle/", views::controle::painel, "controle"),
        Route::with_handler_and_name("/controle/clinica/", get(views::controle::clinica_page).post(views::controle::clinica_submit), "clinica"),
        Route::with_handler_and_name("/controle/agenda/", get(views::controle::agenda_page).post(views::controle::agenda_submit), "config_agenda"),
        Route::with_handler_and_name("/controle/convenios/", get(views::controle::convenios_page).post(views::controle::convenios_submit), "convenios"),
        Route::with_handler_and_name("/controle/convenios/{codigo}/excluir/", post(views::controle::convenio_excluir), "convenio_excluir"),
        Route::with_handler_and_name("/controle/acessos/", get(views::controle::acessos_page).post(views::controle::acessos_submit), "acessos"),
        Route::with_handler_and_name("/controle/medicos/", get(views::controle::medicos_page).post(views::controle::medicos_submit), "medicos"),
        Route::with_handler_and_name("/medico/{codigo}/", views::medico::pep, "pep"),
        Route::with_handler_and_name("/medico/prontuario/{codigo}/", post(views::medico::salvar_prontuario), "salvar_prontuario"),
        Route::with_handler_and_name("/medico/receita/{codigo}/", post(views::medico::emitir_receita), "emitir_receita"),
        Route::with_handler_and_name("/medico/consulta/{codigo}/receita/", views::medico::documento_receita, "documento_receita"),
        Route::with_handler_and_name("/recepcao/", views::recepcao::painel, "recepcao"),
        // fora de /recepcao/pacientes/ para não ser confundida com /recepcao/pacientes/{codigo}/
        Route::with_handler_and_name("/recepcao/chamados/", views::recepcao::chamados, "chamados"),
        Route::with_handler_and_name("/recepcao/eventos/", views::recepcao::eventos_agenda, "eventos_agenda"),
        Route::with_handler_and_name("/recepcao/estado-do-dia/", views::recepcao::estado_do_dia, "estado_do_dia"),
        Route::with_handler_and_name("/recepcao/buscar-pacientes/", views::recepcao::buscar_pacientes, "buscar_pacientes"),
        Route::with_handler_and_name("/recepcao/agenda-medico/", views::recepcao::agenda_medico, "agenda_medico"),
        Route::with_handler_and_name("/recepcao/agenda-semana/", views::recepcao::agenda_semana, "agenda_semana"),
        Route::with_handler_and_name("/recepcao/pacientes/", get(views::recepcao::pacientes_page).post(views::recepcao::pacientes_submit), "pacientes"),
        Route::with_handler_and_name("/recepcao/pacientes/{codigo}/", get(views::recepcao::editar_paciente).post(views::recepcao::editar_submit), "editar_paciente"),
        Route::with_handler_and_name("/recepcao/pacientes/{codigo}/ficha/", views::recepcao::ficha_paciente, "ficha_paciente"),
        Route::with_handler_and_name("/recepcao/agendamentos/", get(views::recepcao::agendamentos_page).post(views::recepcao::agendamentos_submit), "agendamentos"),
        Route::with_handler_and_name("/recepcao/agendamentos/{codigo}/", get(views::recepcao::editar_agendamento).post(views::recepcao::editar_agendamento_submit), "editar_agendamento"),
        Route::with_handler_and_name("/recepcao/agendamentos/{codigo}/status/", post(views::recepcao::mudar_status), "status_agendamento"),
        Route::with_handler_and_name("/recepcao/agendamentos/{codigo}/checkin/", post(views::recepcao::checkin_submit), "checkin_agendamento"),
        Route::with_handler_and_name("/recepcao/agendamentos/{codigo}/triagem/", get(views::recepcao::triagem_page).post(views::recepcao::triagem_submit), "triagem"),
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
