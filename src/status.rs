//! What the collector knows, and the one line the player sees: green, grey or red.

use crate::update::current_version;

/// The result of setting up Rocket League's Stats API, at launch and each time the game answers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Setup {
    Ready,
    /// The ini file was changed while the game may have been running: it reads it at its next launch.
    Changed,
    Problem(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Status {
    pub setup: Setup,
    pub game_connected: bool,
    pub player: Option<String>,
    pub needs_pairing: bool,
    pub pairing: bool,
    pub pairing_error: Option<String>,
    pub queued: usize,
    pub sending_problem: Option<String>,
    pub last_received: bool,
    /// A match is being followed: an update waits for its end.
    pub in_match: bool,
    pub update: Update,
    /// A Windows notification to show once, with an id that changes for each new one.
    pub toast: Option<(u32, String)>,
}

/// Where the collector stands with its own updates.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Update {
    #[default]
    Idle,
    Checking,
    UpToDate,
    CheckFailed,
    Available(String),
    AfterMatch(String),
    Downloading(String),
    Installing,
    Failed(String),
}

impl Update {
    /// The version the « Mettre à jour » button offers, when it is shown.
    pub fn offer(&self) -> Option<&str> {
        match self {
            Self::Available(version) | Self::Failed(version) => Some(version),
            _ => None,
        }
    }

    /// An update is on its way: a check must not replace this state.
    pub fn busy(&self) -> bool {
        matches!(self, Self::AfterMatch(_) | Self::Downloading(_) | Self::Installing)
    }

    /// The small sign on the notification-area icon.
    pub fn badge(&self) -> bool {
        matches!(self, Self::Available(_) | Self::AfterMatch(_) | Self::Failed(_))
    }

    pub fn line(&self) -> String {
        let current = current_version();
        match self {
            Self::Idle => format!("Version v{current}"),
            Self::Checking => "Recherche des mises à jour…".into(),
            Self::UpToDate => format!("À jour (v{current})"),
            Self::CheckFailed => "Impossible de vérifier, réessaie plus tard".into(),
            Self::Available(version) => format!("Nouvelle version v{version} disponible"),
            Self::AfterMatch(_) => "Mise à jour prévue à la fin du match".into(),
            Self::Downloading(_) => "Téléchargement de la mise à jour…".into(),
            Self::Installing => "Installation de la mise à jour…".into(),
            Self::Failed(_) => "Mise à jour impossible, réessaie plus tard".into(),
        }
    }
}

impl Status {
    pub fn new(setup: Setup, player: Option<String>, paired: bool) -> Self {
        Self {
            setup,
            game_connected: false,
            player,
            needs_pairing: !paired,
            pairing: false,
            pairing_error: None,
            queued: 0,
            sending_problem: None,
            last_received: false,
            in_match: false,
            update: Update::Idle,
            toast: None,
        }
    }

    /// Paired and Rocket League already set: the collector can start out of sight.
    pub fn starts_hidden(&self) -> bool {
        !self.needs_pairing && self.setup == Setup::Ready
    }

    /// The game answers, with its settings as `setup` finds them now. A game update puts the Stats API back to its
    /// defaults: then the game runs without it until restarted. A change made earlier still waits for that restart.
    pub fn game_arrived(&mut self, setup: Setup) {
        self.game_connected = true;
        if !(self.setup == Setup::Changed && setup == Setup::Ready) {
            self.setup = setup;
        }
    }

    /// The game is not running: at its next launch, it reads the settings as they are now.
    pub fn game_absent(&mut self) {
        self.game_connected = false;
        if self.setup == Setup::Changed {
            self.setup = Setup::Ready;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Live,
    Waiting,
    Problem,
}

#[derive(Debug, PartialEq, Eq)]
pub struct View {
    pub light: Light,
    pub title: String,
    pub detail: String,
}

fn matches(count: usize) -> String {
    if count > 1 { format!("{count} matchs en attente") } else { format!("{count} match en attente") }
}

pub fn view(status: &Status) -> View {
    let (light, title, detail) = if status.needs_pairing {
        let detail = match (&status.pairing_error, status.pairing) {
            (_, true) => "Association en cours…".to_owned(),
            (Some(error), false) => error.clone(),
            (None, false) => "Entre le code affiché dans ton profil Big Rocket Camp.".to_owned(),
        };
        (Light::Problem, "Association requise", detail)
    } else if let Some(problem) = &status.sending_problem {
        (Light::Problem, "Envoi en attente", format!("{problem} {}.", matches(status.queued)))
    } else if status.game_connected && status.setup == Setup::Changed {
        (Light::Waiting, "Relance Rocket League", "Le jeu vient d’être réglé : tes matchs partiront après.".to_owned())
    } else if status.game_connected {
        let detail = if status.last_received {
            "Dernier match bien reçu par le club."
        } else {
            "Les matchs partent tout seuls à la fin."
        };
        (Light::Live, "En direct", detail.to_owned())
    } else if let Setup::Problem(problem) = &status.setup {
        (Light::Problem, "Rocket League à régler", format!("{problem} Voir l’aide."))
    } else if status.setup == Setup::Changed {
        (Light::Waiting, "Rocket League réglé", "Relance le jeu s’il est ouvert.".to_owned())
    } else {
        (Light::Waiting, "En attente de Rocket League", "Lance le jeu : la pastille passera au vert.".to_owned())
    };
    View { light, title: title.to_owned(), detail }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paired() -> Status {
        Status::new(Setup::Ready, Some("player-one".into()), true)
    }

    #[test]
    fn green_only_while_the_game_is_connected() {
        let mut status = paired();
        assert_eq!(view(&status).light, Light::Waiting);
        status.game_connected = true;
        assert_eq!(view(&status).light, Light::Live);
    }

    #[test]
    fn red_for_pairing_sending_or_setup_problems() {
        let mut status = Status::new(Setup::Ready, None, false);
        assert_eq!(view(&status).title, "Association requise");
        status = paired();
        status.game_connected = true;
        status.sending_problem = Some("Pas de connexion Internet.".into());
        status.queued = 2;
        assert_eq!(view(&status).detail, "Pas de connexion Internet. 2 matchs en attente.");
        status = paired();
        status.setup = Setup::Problem("Dossier du jeu protégé.".into());
        assert_eq!(view(&status).light, Light::Problem);
        status.game_connected = true;
        assert_eq!(view(&status).light, Light::Live);
    }

    #[test]
    fn a_game_launched_after_its_update_asks_for_a_restart_until_it_closes() {
        let mut status = paired();
        status.game_arrived(Setup::Changed);
        assert_eq!(view(&status).light, Light::Waiting);
        assert_eq!(view(&status).title, "Relance Rocket League");
        // Reconnecting to the same game: the file is already set, the game still is not.
        status.game_arrived(Setup::Ready);
        assert_eq!(view(&status).title, "Relance Rocket League");
        status.game_absent();
        status.game_arrived(Setup::Ready);
        assert_eq!(view(&status).light, Light::Live);
    }

    #[test]
    fn a_game_already_running_when_the_collector_set_it_asks_for_a_restart() {
        let mut status = Status::new(Setup::Changed, Some("player-one".into()), true);
        status.game_arrived(Setup::Ready);
        assert_eq!(view(&status).title, "Relance Rocket League");
        // The game was not running when the collector set it: its next launch reads the new settings.
        let mut status = Status::new(Setup::Changed, Some("player-one".into()), true);
        status.game_absent();
        status.game_arrived(Setup::Ready);
        assert_eq!(view(&status).light, Light::Live);
    }

    #[test]
    fn a_game_found_at_its_launch_clears_a_problem_from_the_collector_launch() {
        let mut status = paired();
        status.setup = Setup::Problem("Rocket League introuvable dans Epic Games ou Steam.".into());
        status.game_arrived(Setup::Ready);
        assert_eq!(status.setup, Setup::Ready);
    }

    #[test]
    fn hides_at_launch_only_once_paired_and_set() {
        assert!(paired().starts_hidden());
        assert!(!Status::new(Setup::Changed, Some("player-one".into()), true).starts_hidden());
        assert!(!Status::new(Setup::Ready, None, false).starts_hidden());
    }
}

#[cfg(test)]
mod update_tests {
    use super::Update;

    #[test]
    fn the_button_shows_only_when_an_update_can_start() {
        assert_eq!(Update::Available("0.3.0".into()).offer(), Some("0.3.0"));
        assert_eq!(Update::Failed("0.3.0".into()).offer(), Some("0.3.0"));
        assert_eq!(Update::AfterMatch("0.3.0".into()).offer(), None);
        assert!(Update::AfterMatch("0.3.0".into()).busy());
        assert_eq!(Update::AfterMatch("0.3.0".into()).line(), "Mise à jour prévue à la fin du match");
    }
}
