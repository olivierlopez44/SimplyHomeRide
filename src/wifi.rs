//! Home trainer relié en Wi-Fi (« Direct Connect »), indépendamment du Bluetooth.
use crate::ble::{drive, power_range, Device, Event, Link, Pipe, Res, Role, WIFI};
use crate::diag::{discover, Tnp};
use crate::journal;
use crate::proto::{self, Target};
use std::net::SocketAddr;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::time::sleep;

/// Suit le home trainer choisi en Wi-Fi. Sinon, propose ceux du réseau.
pub async fn run(ev: Sender<Event>, mut wanted: watch::Receiver<Option<Device>>, target: watch::Receiver<Target>) {
    loop {
        let want = wanted.borrow_and_update().clone();
        tokio::select! {
            r = wanted.changed() => if r.is_err() { return },
            _ = serve(want, &ev, &target) => {}
        }
    }
}

async fn serve(want: Option<Device>, ev: &Sender<Event>, target: &watch::Receiver<Target>) {
    let Some(name) = want.as_ref().and_then(|d| d.id.strip_prefix(WIFI)) else {
        loop {
            let _ = discover(|f, _| {
                if f.services.is_empty() || f.services.contains(&proto::SVC_FTMS) {
                    let _ = ev.send(Event::Found(Role::Trainer, Device { id: format!("{WIFI}{}", f.name), name: f.name }));
                }
            })
            .await;
            sleep(Duration::from_secs(2)).await;
        }
    };
    let mut last = None;
    loop {
        let r = trainer(name, &mut last, ev, target).await;
        let _ = ev.send(Event::Control(false));
        let _ = ev.send(Event::Link(Role::Trainer, Link::Searching));
        if let Err(e) = r {
            journal::error(format!("Home trainer Wi-Fi : {e}"));
        }
        sleep(Duration::from_secs(1)).await;
    }
}

/// L'adresse peut changer d'un jour à l'autre : l'appareil est retrouvé par son nom.
async fn find(name: &str) -> Res<SocketAddr> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let search = discover(|f, at| {
        if f.name == name {
            let _ = tx.send(at);
        }
    });
    tokio::select! {
        Some(at) = rx.recv() => Ok(at),
        r = search => { r?; Err("home trainer introuvable sur le réseau".into()) }
    }
}

/// `last` : dernière adresse qui a répondu, essayée d'abord pour se reconnecter plus vite.
async fn trainer(name: &str, last: &mut Option<SocketAddr>, ev: &Sender<Event>, target: &watch::Receiver<Target>) -> Res<()> {
    let at = match last.take() {
        Some(at) => at,
        None => find(name).await?,
    };
    let _ = ev.send(Event::Link(Role::Trainer, Link::Connecting));
    let (pipe, range) = open(at).await?;
    *last = Some(at);
    drive(pipe, range, ev, target).await
}

async fn open(at: SocketAddr) -> Res<(Pipe, (i16, i16))> {
    let (mut t, has) = Tnp::open(at).await?;
    if !has.contains(&proto::C_CONTROL) || !has.contains(&proto::C_BIKE_DATA) {
        return Err("home trainer non pilotable en FTMS".into());
    }
    if !t.enable(proto::C_CONTROL).await? || !t.enable(proto::C_BIKE_DATA).await? {
        return Err("mesures refusées par le home trainer".into());
    }
    if has.contains(&proto::C_STATUS) {
        t.enable(proto::C_STATUS).await?;
    }
    let range = if has.contains(&proto::C_POWER_RANGE) { t.read(proto::C_POWER_RANGE).await?.and_then(|b| power_range(&b)) } else { None };
    Ok((Pipe::Net(t), range.unwrap_or((0, 2000))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    /// Faux home trainer : répond au pilotage avant même d'accuser réception, en paquets coupés.
    #[tokio::test]
    async fn pilotage_wifi() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = l.local_addr().unwrap();
        let writes = Arc::new(Mutex::new(vec![]));
        let seen = writes.clone();
        tokio::spawn(async move {
            let mut s = l.accept().await.unwrap().0;
            let (ctl, bike, range) = (proto::C_CONTROL.as_bytes(), proto::C_BIKE_DATA.as_bytes(), proto::C_POWER_RANGE.as_bytes());
            let msg = |kind: u8, seq: u8, d: &[u8]| [&[1, kind, seq, 0, 0, d.len() as u8][..], d].concat();
            loop {
                let mut h = [0u8; 6];
                if s.read_exact(&mut h).await.is_err() {
                    return;
                }
                let mut d = vec![0; h[5] as usize];
                s.read_exact(&mut d).await.unwrap();
                let mut out = vec![];
                let r = match h[1] {
                    1 => proto::SVC_FTMS.as_bytes().to_vec(),
                    2 => [&d[..], ctl, &[6], bike, &[4], range, &[1]].concat(),
                    3 => [&range[..], &[50, 0, 44, 1, 1, 0]].concat(),
                    4 => {
                        seen.lock().unwrap().push(d[16..].to_vec());
                        out = msg(6, 0, &[&ctl[..], &[0x80, d[16], 1]].concat());
                        d[..16].to_vec()
                    }
                    5 => d[..16].to_vec(),
                    k => panic!("demande inattendue {k}"),
                };
                out.extend(msg(h[1], h[2], &r));
                if h[1] == 4 {
                    out.extend(msg(6, 0, &[&bike[..], &[0x41, 0, 210, 0]].concat()));
                }
                for part in out.chunks(9) {
                    s.write_all(part).await.unwrap();
                    sleep(Duration::from_millis(2)).await;
                }
            }
        });
        let (ev, events) = std::sync::mpsc::channel();
        let (set, target) = watch::channel(Target::Idle);
        let mut last = Some(at);
        let session = trainer("", &mut last, &ev, &target);
        let orders = async {
            sleep(Duration::from_millis(1500)).await;
            set.send(Target::Erg(200)).unwrap();
            sleep(Duration::from_millis(1000)).await;
            // au-delà de ce que le home trainer accepte
            set.send(Target::Erg(900)).unwrap();
            sleep(Duration::from_millis(1000)).await;
        };
        tokio::select! { r = session => panic!("arrêt : {r:?}"), _ = orders => {} }
        let erg = |w: i16| Target::Erg(w).encode();
        let expected = [proto::REQUEST_CONTROL.to_vec(), proto::START.to_vec(), Target::Idle.encode(), erg(200), erg(300)];
        assert_eq!(*writes.lock().unwrap(), expected);
        let events: Vec<_> = events.try_iter().collect();
        assert!(events.iter().any(|e| matches!(e, Event::Link(Role::Trainer, Link::Connected))));
        assert!(events.iter().any(|e| matches!(e, Event::Control(true))));
        assert!(events.iter().any(|e| matches!(e, Event::Bike(b) if b.power == Some(210.0))));
    }
}
