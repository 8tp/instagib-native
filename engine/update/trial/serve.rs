//! serve VERSION BUILD PACKAGE: that release on a server of this computer's, signed with a key made
//! for nothing else. Says what a test build wants in `AIM_TRIAL`, and stays until it is ended.

use aim_update::testing::{Server, Signer, written};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [version, build, package] = args.as_slice() else { panic!("serve VERSION BUILD PACKAGE") };
    let package = std::fs::read(package).unwrap();
    let (server, signer) = (Server::start(), Signer::new(1));
    let mut channel = written(1, version, &package);
    channel.packages.iter_mut().for_each(|p| p.build = build.clone());
    server.put(&signer, &channel, &package);
    println!("{} {}", server.origin, signer.public());
    loop {
        std::thread::park();
    }
}
