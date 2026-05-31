use super::{checksum::Checksum, idea::Idea, package::Package, Event};
use crossbeam::channel::{Receiver, Sender};
use std::collections::VecDeque;
use std::sync::Arc;
use parking_lot::Mutex;

pub struct Student {
    id: usize,
    idea: Option<Idea>,
    pkgs: VecDeque<Package>,
    skipped_idea: bool,
    idea_sender: Sender<Event>,   
    idea_recv: Receiver<Event>,   
    pkg_sender: Sender<Event>,    
    pkg_recv: Receiver<Event>,    
}

impl Student {
    pub fn new(
        id: usize,
        idea_sender: Sender<Event>,
        idea_recv: Receiver<Event>,
        pkg_sender: Sender<Event>,
        pkg_recv: Receiver<Event>,
    ) -> Self {
        Self {
            id,
            idea_sender,
            idea_recv,
            pkg_sender,
            pkg_recv,
            idea: None,
            pkgs: VecDeque::new(),
            skipped_idea: false,
        }
    }

    fn build_idea(
        &mut self,
        local_idea_checksum: &mut Checksum,
        local_pkg_checksum: &mut Checksum,
    ) {
        if let Some(ref idea) = self.idea {
            
            
            let pkgs_required = idea.num_pkg_required;
            if pkgs_required <= self.pkgs.len() {
                let idea_name = idea.name.clone();
                let pkgs_used: Vec<Package> = self.pkgs.drain(0..pkgs_required).collect();

                local_idea_checksum.update(Checksum::with_sha256(&idea_name));
                for pkg in pkgs_used.iter() {
                    local_pkg_checksum.update(Checksum::with_sha256(&pkg.name));
                }
                self.idea = None;
            }
        }
    }

    pub fn run(&mut self, idea_checksum: Arc<Mutex<Checksum>>, pkg_checksum: Arc<Mutex<Checksum>>) {
        let mut local_idea_checksum = Checksum::default();
        let mut local_pkg_checksum = Checksum::default();

        let idea_recv = self.idea_recv.clone();
        let pkg_recv = self.pkg_recv.clone();

        loop {
            crossbeam::select! {
                recv(idea_recv) -> msg => {
                    match msg.unwrap() {
                        Event::NewIdea(idea) => {
                            if self.idea.is_none() {
                                self.idea = Some(idea);
                                self.build_idea(&mut local_idea_checksum, &mut local_pkg_checksum);
                            } else {
                                self.idea_sender.send(Event::NewIdea(idea)).unwrap();
                                self.skipped_idea = true;
                            }
                        }
                        Event::OutOfIdeas => {
                            if self.skipped_idea || self.idea.is_some() {
                                self.idea_sender.send(Event::OutOfIdeas).unwrap();
                                self.skipped_idea = false;
                            } else {
                                for pkg in self.pkgs.drain(..) {
                                    self.pkg_sender.send(Event::DownloadComplete(pkg)).unwrap();
                                }
                                idea_checksum.lock().update(local_idea_checksum);
                                pkg_checksum.lock().update(local_pkg_checksum);
                                return;
                            }
                        }
                        Event::DownloadComplete(_) => unreachable!(),
                    }
                }
                recv(pkg_recv) -> msg => {
                    if let Ok(Event::DownloadComplete(pkg)) = msg {
                        self.pkgs.push_back(pkg);
                        self.build_idea(&mut local_idea_checksum, &mut local_pkg_checksum);
                    }
                }
            }
        }
    }
}
