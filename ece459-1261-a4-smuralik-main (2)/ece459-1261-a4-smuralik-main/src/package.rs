use super::checksum::Checksum;
use super::Event;
use crossbeam::channel::Sender;
use std::sync::Arc;
use parking_lot::Mutex;

pub struct Package {
    pub name: String,
}

pub struct PackageDownloader {
    pkg_start_idx: usize,
    num_pkgs: usize,
    event_sender: Sender<Event>,
    packages: Arc<Vec<String>>,
}

impl PackageDownloader {
    pub fn new(pkg_start_idx: usize, num_pkgs: usize, event_sender: Sender<Event>, packages: Arc<Vec<String>>) -> Self {
        Self {
            pkg_start_idx,
            num_pkgs,
            event_sender,
            packages,
        }
    }

    pub fn run(&self, pkg_checksum: Arc<Mutex<Checksum>>) {
        let mut local_checksum = Checksum::default(); // local checksum so no locking
        // Generate a set of packages and place them into the event queue
        // Update the package checksum with each package name
        for i in 0..self.num_pkgs {
            let name = self.packages[(self.pkg_start_idx + i) % self.packages.len()].clone();
            local_checksum.update(Checksum::with_sha256(&name));
            self.event_sender
            .send(Event::DownloadComplete(Package { name }))
            .unwrap();
        }
        pkg_checksum.lock().update(local_checksum);
    }
}

