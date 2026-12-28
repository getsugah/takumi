//! Takumi — application Qt6/QML.

pub mod pont;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QString, QUrl};

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("TAKUMI_JOURNAL")
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn")),
        )
        .init();

    let mut app = QGuiApplication::new();
    if let Some(mut a) = app.as_mut() {
        a.as_mut().set_application_name(&QString::from("Takumi"));
        a.as_mut().set_application_version(&QString::from(env!("CARGO_PKG_VERSION")));
        a.as_mut().set_organization_name(&QString::from("Takumi"));
    }
    QGuiApplication::set_desktop_file_name(&QString::from("takumi"));
    let mut engine = QQmlApplicationEngine::new();
    if let Some(e) = engine.as_mut() {
        e.load(&QUrl::from("qrc:/qt/qml/org/takumi/qml/Main.qml"));
    }
    if let Some(a) = app.as_mut() {
        std::process::exit(a.exec());
    }
}
