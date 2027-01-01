//! Optional local control plane. No HTTP listener is started by the desktop or CLI.
mod control;
use anyhow::{Context, Result, bail, ensure};
use axum::{
    Json, Router,
    body::Body,
    extract::{
        DefaultBodyLimit, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{HeaderMap, Request, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use qrcode::{QrCode, render::unicode::Dense1x2};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    io::IsTerminal,
    net::{Ipv4Addr, SocketAddrV4},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::{sync::oneshot, time::timeout};

const HELP: &str = "Sonara Server — télécommande locale
  sonara-server [--demo] [--lan | --bind IP] [--port PORT]
  sonara-server --origin https://sonara.example.org

Par défaut : http://127.0.0.1:8787 (PC uniquement).
--lan      Détecter une IPv4 privée et ouvrir le contrôle sur cette interface.
--bind IP  Choisir une IPv4 privée précise ou 127.0.0.1.
--port     Port TCP (8787 par défaut).
--origin   Origine HTTPS du proxy local, écoute limitée à la boucle locale.
--mdns     Annoncer le serveur LAN via Avahi sur cette interface.
--demo     Appareils fictifs sans accès Bluetooth ni audio.
HTTP local en clair : utilisez uniquement un réseau privé de confiance.
Entrée révoque la session et crée un nouveau QR. Ctrl+C arrête le serveur.";

#[derive(Debug)]
struct Config {
    addr: SocketAddrV4,
    origin: String,
    demo: bool,
    mdns: bool,
}
fn lan_ip() -> Result<Ipv4Addr> {
    let data = crate::audio::run(
        "ip",
        &["-j", "-4", "address", "show", "up", "scope", "global"],
    )?;
    let links: Vec<Value> = serde_json::from_str(&data)?;
    let defaults: Vec<Value> = serde_json::from_str(&crate::audio::run(
        "ip",
        &["-j", "-4", "route", "show", "default"],
    )?)?;
    let mut preferred = Vec::new();
    let mut ips = Vec::new();
    for link in links {
        if let Some(infos) = link["addr_info"].as_array() {
            for i in infos {
                if let Some(ip) = i["local"]
                    .as_str()
                    .and_then(|s| s.parse::<Ipv4Addr>().ok())
                    .filter(Ipv4Addr::is_private)
                {
                    if defaults.iter().any(|r| r["dev"] == link["ifname"]) {
                        preferred.push(ip);
                    }
                    ips.push(ip);
                }
            }
        }
    }
    if preferred.len() == 1 {
        return Ok(preferred[0]);
    }
    ensure!(
        ips.len() == 1,
        "Choisissez votre interface avec --bind IP. Adresses privées détectées : {ips:?}"
    );
    Ok(ips[0])
}
fn config(args: &[String]) -> Result<Config> {
    let mut ip = None;
    let mut port = 8787;
    let mut demo = false;
    let mut mdns = false;
    let mut origin = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--mdns" => mdns = true,
            "--demo" => demo = true,
            "--port" => port = it.next().context("Port manquant")?.parse()?,
            "--bind" if ip.is_none() => {
                ip = Some(
                    it.next()
                        .context("Adresse manquante")?
                        .parse::<Ipv4Addr>()?,
                )
            }
            "--lan" if ip.is_none() => ip = Some(lan_ip()?),
            "--origin" => origin = Some(it.next().context("Origine manquante")?.clone()),
            _ => bail!("Option invalide : {a}. Utilisez --help."),
        }
    }
    let ip = ip.unwrap_or(Ipv4Addr::LOCALHOST);
    ensure!(
        port != 0 && (ip.is_loopback() || ip.is_private()),
        "Choisissez un port non nul et une IPv4 locale ou privée."
    );
    let addr = SocketAddrV4::new(ip, port);
    if let Some(ref url) = origin {
        let uri = url.parse::<axum::http::Uri>()?;
        ensure!(
            ip.is_loopback()
                && uri.scheme_str() == Some("https")
                && uri.host().is_some()
                && !url.contains('@')
                && url == &format!("https://{}", uri.authority().context("Hôte manquant")?),
            "--origin attend une origine HTTPS sans chemin, sur écoute locale."
        );
    }
    ensure!(
        !mdns || ip.is_private(),
        "--mdns exige --lan ou --bind avec une IPv4 privée"
    );
    Ok(Config {
        mdns,
        addr,
        origin: origin.unwrap_or_else(|| {
            if port == 80 {
                format!("http://{ip}")
            } else {
                format!("http://{addr}")
            }
        }),
        demo,
    })
}
fn secret() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("Aléa système indisponible");
    format!("{:032x}", u128::from_le_bytes(bytes))
}
struct Access {
    ticket: Option<String>,
    session: Option<String>,
    expires: Instant,
}
impl Access {
    fn new() -> Self {
        Self {
            ticket: Some(secret()),
            session: None,
            expires: Instant::now() + Duration::from_secs(300),
        }
    }
    fn matches(&self, key: &Option<String>, candidate: &str) -> bool {
        self.expires > Instant::now()
            && key
                .as_ref()
                .is_some_and(|k| bool::from(k.as_bytes().ct_eq(candidate.as_bytes())))
    }
    fn exchange(&mut self, code: &str) -> Option<String> {
        if !self.matches(&self.ticket, code) {
            return None;
        }
        self.ticket = None;
        self.expires = Instant::now() + Duration::from_secs(12 * 3600);
        self.session = Some(secret());
        self.session.clone()
    }
    fn display(&self, origin: &str) {
        let url = format!("{origin}/#pair={}", self.ticket.as_deref().unwrap());
        println!("\nOuvrez ce lien privé ou scannez le QR sous 5 minutes :\n{url}");
        if std::io::stdout().is_terminal()
            && let Ok(qr) = QrCode::new(&url)
        {
            let module = qr
                .render::<Dense1x2>()
                .dark_color(Dense1x2::Light)
                .light_color(Dense1x2::Dark)
                .build();
            println!("\x1b[97;40m{module}\x1b[0m");
        }
        println!("Entrée : révoquer et renouveler le QR  ·  Ctrl+C : arrêter");
    }
}
#[derive(Clone)]
struct Server {
    auth: Arc<Mutex<Access>>,
    origin: String,
    queue: control::Queue,
    updates: control::Updates,
}
impl Server {
    fn valid(&self, key: &str) -> bool {
        let a = self.auth.lock().unwrap();
        a.matches(&a.session, key)
    }
    fn token<'a>(&self, h: &'a HeaderMap) -> Option<&'a str> {
        h.get(header::AUTHORIZATION)?
            .to_str()
            .ok()?
            .strip_prefix("Bearer ")
            .filter(|s| self.valid(s))
    }
}
type Api = Result<Json<Value>, StatusCode>;
#[derive(Deserialize)]
struct Pair {
    code: String,
}
async fn pair(State(s): State<Server>, Json(p): Json<Pair>) -> Api {
    let session = s
        .auth
        .lock()
        .unwrap()
        .exchange(&p.code)
        .ok_or(StatusCode::UNAUTHORIZED)?;
    Ok(Json(json!({"token":session})))
}
async fn logout(State(s): State<Server>, h: HeaderMap) -> Api {
    let key = s.token(&h).ok_or(StatusCode::UNAUTHORIZED)?;
    let mut a = s.auth.lock().unwrap();
    if a.matches(&a.session, key) {
        a.session = None;
    }
    Ok(Json(json!({})))
}
async fn discover(State(s): State<Server>, h: HeaderMap) -> Api {
    s.token(&h).ok_or(StatusCode::UNAUTHORIZED)?;
    if s.updates.borrow()["demo"] == true {
        return Ok(Json(json!([])));
    }
    let results = tokio::task::spawn_blocking(crate::discovery::browse)
        .await
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(Json(json!(results)))
}
async fn read(State(s): State<Server>, h: HeaderMap) -> Api {
    s.token(&h).ok_or(StatusCode::UNAUTHORIZED)?;
    Ok(Json(s.updates.borrow().clone()))
}
async fn action(State(s): State<Server>, h: HeaderMap, Json(cmd): Json<control::Command>) -> Api {
    s.token(&h).ok_or(StatusCode::UNAUTHORIZED)?;
    let (tx, rx) = oneshot::channel();
    s.queue
        .try_send(control::Request(cmd, tx))
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    let result = timeout(Duration::from_secs(35), rx)
        .await
        .map_err(|_| StatusCode::GATEWAY_TIMEOUT)?
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    match result {
        Ok(v) => Ok(Json(v)),
        Err(e) => {
            eprintln!("Commande refusée : {e}");
            Err(StatusCode::CONFLICT)
        }
    }
}
async fn upgrade(State(s): State<Server>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(256)
        .max_frame_size(256)
        .on_upgrade(move |socket| stream(socket, s))
}
async fn stream(mut socket: WebSocket, mut s: Server) {
    let Ok(Some(Ok(Message::Text(token)))) = timeout(Duration::from_secs(5), socket.recv()).await
    else {
        return;
    };
    let mut heartbeat = tokio::time::interval(Duration::from_secs(3));
    loop {
        if !s.valid(&token) {
            let _ = socket.send(Message::Close(None)).await;
            break;
        }
        let body = s.updates.borrow_and_update().to_string();
        if !matches!(
            timeout(
                Duration::from_secs(5),
                socket.send(Message::Text(body.into()))
            )
            .await,
            Ok(Ok(()))
        ) {
            break;
        }
        tokio::select! {
            result=s.updates.changed()=>if result.is_err(){break},
            _=heartbeat.tick()=>{},
            msg=socket.recv()=>if !matches!(msg,Some(Ok(Message::Pong(_)))){break},
        }
    }
}
async fn guard(State(s): State<Server>, req: Request<Body>, next: Next) -> Response {
    let origin = req.headers().get(header::ORIGIN);
    let host = s.origin.split_once("://").unwrap().1;
    if req.headers().get(header::HOST).is_none_or(|h| h != host)
        || origin.is_some_and(|o| o != s.origin.as_str())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut response = next.run(req).await;
    let h = response.headers_mut();
    h.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    h.insert("referrer-policy", "no-referrer".parse().unwrap());
    h.insert("x-content-type-options", "nosniff".parse().unwrap());
    let ws = s.origin.replacen("http", "ws", 1);
    let policy = format!(
        "default-src 'self'; connect-src 'self' {ws}; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'"
    );
    h.insert("content-security-policy", policy.parse().unwrap());
    response
}
fn routes(s: Server) -> Router {
    macro_rules! asset {
        ($path:literal,$mime:literal) => {
            get(|| async {
                (
                    [(header::CONTENT_TYPE, $mime)],
                    include_bytes!(concat!("../../web/", $path)).as_slice(),
                )
            })
        };
    }
    Router::new()
        .route("/", asset!("index.html", "text/html; charset=utf-8"))
        .route("/remote.css", asset!("remote.css", "text/css"))
        .route("/remote.js", asset!("remote.js", "text/javascript"))
        .route("/sw.js", asset!("sw.js", "text/javascript"))
        .route(
            "/manifest.webmanifest",
            asset!("manifest.webmanifest", "application/manifest+json"),
        )
        .route("/icon-192.png", asset!("icon-192.png", "image/png"))
        .route("/icon-512.png", asset!("icon-512.png", "image/png"))
        .route("/api/pair", post(pair))
        .route("/api/logout", post(logout))
        .route("/api/discover", post(discover))
        .route("/api/state", get(read))
        .route("/api/control", post(action))
        .route("/api/events", get(upgrade))
        .layer(DefaultBodyLimit::max(4096))
        .layer(middleware::from_fn_with_state(s.clone(), guard))
        .with_state(s)
}
pub fn start(args: &[String]) -> Result<()> {
    if matches!(args.first().map(String::as_str), Some("-h" | "--help")) {
        println!("{HELP}");
        return Ok(());
    }
    let config = config(args)?;
    let listener = std::net::TcpListener::bind(config.addr)?;
    listener.set_nonblocking(true)?;
    let _advertisement = config
        .mdns
        .then(|| crate::discovery::publish(config.addr))
        .transpose()
        .context("Annonce impossible, vérifiez Avahi")?;
    let (queue, updates) = control::spawn(config.demo);
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(async move {
            let listener = tokio::net::TcpListener::from_std(listener)?;
            if !config.addr.ip().is_loopback() {
                eprintln!(
                    "HTTP en clair. Réseau privé de confiance uniquement. Ne partagez pas le lien."
                );
            }
            let origin = config.origin;
            let auth = Arc::new(Mutex::new(Access::new()));
            auth.lock().unwrap().display(&origin);
            if std::io::stdin().is_terminal() {
                let (a, url) = (auth.clone(), origin.clone());
                std::thread::spawn(move || {
                    for line in std::io::stdin().lines() {
                        if line.is_err() {
                            break;
                        }
                        let mut access = a.lock().unwrap();
                        *access = Access::new();
                        access.display(&url);
                    }
                });
            }
            axum::serve(
                listener,
                routes(Server {
                    auth,
                    origin,
                    queue,
                    updates,
                }),
            )
            .await?;
            Ok(())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_binding() {
        let parse = |args: &[&str]| config(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert!(parse(&[]).unwrap().addr.ip().is_loopback());
        assert!(parse(&["--mdns"]).is_err());
        assert!(parse(&["--bind", "10.0.0.1", "--mdns"]).unwrap().mdns);
        assert!(parse(&["--bind", "192.168.1.5"]).is_ok());
        assert!(parse(&["--bind", "0.0.0.0"]).is_err());
        assert!(parse(&["--bind", "8.8.8.8"]).is_err());
        assert!(parse(&["--origin", "http://example.org"]).is_err());
        assert!(parse(&["--origin", "https://example.org", "--bind", "10.0.0.1"]).is_err());
    }
    #[test]
    fn single_use() {
        let mut a = Access::new();
        let code = a.ticket.clone().unwrap();
        assert!(a.exchange("bad").is_none());
        let token = a.exchange(&code).unwrap();
        assert!(a.exchange(&code).is_none());
        assert!(a.matches(&a.session, &token));
        a.expires = Instant::now();
        assert!(!a.matches(&a.session, &token));
        let mut fresh = Access::new();
        assert!(fresh.exchange(&code).is_none());
        fresh.expires = Instant::now();
        assert!(fresh.exchange(&fresh.ticket.clone().unwrap()).is_none());
    }
}
