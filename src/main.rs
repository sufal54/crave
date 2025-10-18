mod handlers;

use handlers::{ get_file, upload_file };
use actix_web::{ web, App, HttpServer };

use std::{ env };

use std::path::{ PathBuf };

#[derive(Clone)]
struct AppStore {
    home_dir: PathBuf,
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    let port = 5782_u16;
    println!("Server running at http://0.0.0.0:{}", port);

    let app_store = if let Some(mut home_dir) = env::home_dir() {
        home_dir.push("crave");
        AppStore {
            home_dir: home_dir,
        }
    } else {
        AppStore {
            home_dir: "./crave".into(),
        }
    };

    HttpServer::new(move ||
        App::new()
            .app_data(web::Data::new(app_store.clone()))
            .service(upload_file)
            .service(get_file)
    )
        .bind(("0.0.0.0", port))?
        .run().await
}
