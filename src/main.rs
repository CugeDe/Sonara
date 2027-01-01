mod audio;
mod bluetooth;
mod cli;
#[cfg(feature = "gui")]
mod desktop;
mod discovery;
mod profiles;
#[cfg(feature = "server")]
mod server;
mod status;

use anyhow::Result;

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    #[cfg(feature = "server")]
    {
        if args.first().is_some_and(|x| x == "serve") {
            return server::start(&args[1..]);
        }
        if std::env::args()
            .next()
            .is_some_and(|x| x.rsplit('/').next() == Some("sonara-server"))
        {
            return server::start(&args);
        }
    }
    #[cfg(not(feature = "server"))]
    if args.first().is_some_and(|x| x == "serve") {
        anyhow::bail!("Installez le serveur avec ./install.sh --server");
    }
    #[cfg(feature = "gui")]
    if args.is_empty() {
        return desktop::start();
    }
    cli::run(&args)
}
