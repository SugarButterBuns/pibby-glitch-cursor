//! Credits for the Pibby Glitch Cursor. Used by the installer app's Credits window and to write
//! CREDITS.md (`cargo xtask credits`).
//!
//! Sources (taken from the GameBanana credits sections):
//! * <https://gamebanana.com/tools/15314>: Pibby Apocalypse Cursor Recreation Script
//! * <https://gamebanana.com/wips/73842>: Pibby: Apocalypse

use std::fmt::Write;

pub struct Script {
    pub title: &'static str,
    pub url: &'static str,
    pub author: &'static str,
    pub author_url: &'static str,
    pub role: &'static str,
}

pub struct Mod {
    pub title: &'static str,
    pub url: &'static str,
    pub license: &'static str,
    pub license_url: &'static str,
}

pub struct Group {
    pub name: &'static str,
    pub people: &'static [Person],
}

pub struct Person {
    pub name: &'static str,
    pub role: &'static str,
    /// Their profile page, if they have one.
    pub url: Option<&'static str>,
}

const fn linked(name: &'static str, role: &'static str, url: &'static str) -> Person {
    Person { name, role, url: Some(url) }
}

const fn unlinked(name: &'static str, role: &'static str) -> Person {
    Person { name, role, url: None }
}

pub const SCRIPT: Script = Script {
    title: "Pibby Apocalypse Cursor Recreation Script",
    url: "https://gamebanana.com/tools/15314",
    author: "jarekboho",
    author_url: "https://gamebanana.com/members/2145650",
    role: "Coder",
};

pub const MOD: Mod = Mod {
    title: "Pibby: Apocalypse",
    url: "https://gamebanana.com/wips/73842",
    license: "CC BY-NC 4.0, credited to the Pibby: Apocalypse Team",
    license_url: "https://creativecommons.org/licenses/by-nc/4.0/",
};

pub const MOD_CREDITS: &[Group] = &[
    Group {
        name: "(Co-)Directors",
        people: &[
            linked("BAUDASlel", "Owner, Director, Lead Artist & Animator", "https://gamebanana.com/members/2577684"),
            unlinked("Andrew.fla", "Co-Director, Artist & Animator"),
        ],
    },
    Group {
        name: "Composers",
        people: &[
            linked("Corn_Yumi", "Composer", "https://www.youtube.com/channel/UC4f3GEd5NvntpjgG_8PUC4w"),
            linked("SevcExt277", "Composer", "https://gamebanana.com/members/2117633"),
            linked("Rareblin", "Composer", "https://gamebanana.com/members/1851159"),
            linked("VibreProductions", "Composer", "https://gamebanana.com/members/2047506"),
            linked("SmokeCannon", "Composer", "https://gamebanana.com/members/1945076"),
            unlinked("SuxeseDanak", "Composer"),
            linked("Crie7987", "Composer", "https://gamebanana.com/members/2156708"),
            linked("HayseedHere", "Composer & Chromatic Creator", "https://gamebanana.com/members/1784591"),
            linked("ezzythecat", "Composer", "https://gamebanana.com/members/2220617"),
        ],
    },
    Group {
        name: "Artists & Animator",
        people: &[
            linked("legoquail", "Lead Artist", "https://gamebanana.com/members/3401118"),
            linked("Wase7/7", "Artist & Animator", "https://gamebanana.com/members/2029178"),
            linked("SuperBonk06", "Artist & Animator", "https://gamebanana.com/members/1891544"),
            unlinked("Vurn", "Artist & Animator"),
            linked("Kwispy", "Artist & Animator", "https://gamebanana.com/members/1787920"),
            linked("Alex_Draw0", "Artist & Animator", "https://gamebanana.com/members/2293993"),
            linked("Dul", "Artist & Animator", "https://gamebanana.com/members/2165818"),
            linked("Yoroimationarts", "Artist", "https://gamebanana.com/members/3109807"),
            linked("AnHD10", "Artist", "https://gamebanana.com/members/2989990"),
            unlinked("_Nomie_", "Concept Artist"),
            unlinked("Revenant", "Concept Artist"),
            unlinked("fwostedfwakes (Brave)", "Artist & Animator"),
            linked("Gray_Universe", "Animator & Voice Actor", "https://gamebanana.com/members/2443737"),
            unlinked("AngeloToons", "Artist"),
            unlinked("Beclov", "Artist"),
            linked("CalavazinX", "Artist", "https://gamebanana.com/members/3689970"),
            unlinked("Erick Animations", "Artist & Animator"),
            unlinked("Evdeebz", "Artist"),
            unlinked("Idiot Boy", "Artist"),
            unlinked("Marsball", "Artist"),
            linked("Greenfris2", "Artist", "https://gamebanana.com/members/1777286"),
        ],
    },
    Group {
        name: "Charters",
        people: &[
            linked("NightmareXoNIX", "Charter", "https://gamebanana.com/members/1847244"),
            linked("Crystal_Dystopia", "Charter", "https://gamebanana.com/members/2818650"),
            linked("Darkf0rm", "Charter", "https://gamebanana.com/members/2115932"),
            linked("Lemmeo", "Charter", "https://gamebanana.com/members/2054946"),
            unlinked("Amy Roseberry", "Charter"),
        ],
    },
    Group {
        name: "Programmers",
        people: &[
            linked("Aaron_R", "Lead Programmer", "https://gamebanana.com/members/2121879"),
            linked("jason !", "Programmer & Charter", "https://gamebanana.com/members/1963050"),
            linked("Schweizer", "Programmer", "https://gamebanana.com/members/1442677"),
            linked("_Tinny_", "Programmer", "https://gamebanana.com/members/2107527"),
            linked("ADA_Funni", "Programmer", "https://gamebanana.com/members/2084073"),
            unlinked("Finn_nxtsprxng", "Programmer"),
        ],
    },
    Group {
        name: "Voice Actors",
        people: &[
            unlinked("MakaSakura", "Voice Actor"),
            linked("Psycho_VA", "Voice Actor", "https://gamebanana.com/members/2138748"),
            linked("Appletime", "Voice Actor", "https://gamebanana.com/members/2784821"),
            linked("VoicesByCorey", "Voice Actor", "https://www.youtube.com/@VoicesByCorey"),
        ],
    },
    Group { name: "Trailer Assistance", people: &[unlinked("CleanCosmos", "Trailer Assistance")] },
    Group {
        name: "Chromatic Creators",
        people: &[linked("MiniSymba", "Chromatic Creator", "https://gamebanana.com/members/2154701")],
    },
    Group {
        name: "Former Devs",
        people: &[
            linked(
                "dayybloom",
                "Creator, (Former) Owner, Director and Artist",
                "https://gamebanana.com/members/2052911",
            ),
            linked(
                "TheKylevi",
                "(Former) Director, Composer, Sound Designer/Producer & Mastering Engineer",
                "https://gamebanana.com/members/2080114",
            ),
            linked("GoddessAwe", "(Former) Co-Director & Musician", "https://gamebanana.com/members/2143111"),
            linked(
                "Ghost1862887",
                "(Former) Owner, Director, Programmer, Voice Actor and Animator",
                "https://gamebanana.com/members/1862887",
            ),
            linked("Ghost2221687", "(Former) Composer", "https://gamebanana.com/members/2221687"),
            linked("vtm1ns", "(Former) Composer", "https://gamebanana.com/members/2257760"),
            linked("Sodu.mp3", "(Former) Composer", "https://gamebanana.com/members/2181614"),
            linked("RaiperStyle", "(Former) Artist & VFX Specialist", "https://gamebanana.com/members/2394137"),
            linked("L-C 380", "(Former) Artist (For Credits & Angy Pibby)", "https://gamebanana.com/members/2464598"),
            unlinked("Cruz_disc", "(Former) Animator"),
            unlinked("Nazmee Jaafar", "(Former) Artist"),
            linked("TormentedProgram", "(Former) Programmer", "https://gamebanana.com/members/2030850"),
            linked("Nebula_Zorua", "(Former) Programmer", "https://gamebanana.com/members/1775208"),
            linked("Scissor", "(Former) LUA Programmer", "https://gamebanana.com/members/1825071"),
            linked("fakeburritos123", "(Former) Charter", "https://gamebanana.com/members/2022498"),
            linked("Enderrot", "(Former) Charter", "https://gamebanana.com/members/1880111"),
            linked("Fidy50", "(Former) Charter", "https://gamebanana.com/members/1833903"),
            linked("SilverBonnie", "(Former) Charter", "https://gamebanana.com/members/1784169"),
        ],
    },
    Group {
        name: "Special Thanks",
        people: &[
            linked("Jakeneutron", "Inspiration & Playtester", "https://gamebanana.com/members/1854557"),
            linked("Shadow Mario", "Psych Engine", "https://gamebanana.com/members/1735892"),
            linked("riveren", "Psych Engine", "https://gamebanana.com/members/1813143"),
            unlinked("Erick Animations", "Main Menu Idea (For Demo to V0.71)"),
            linked("data5", "Camera Tilt Script", "https://gamebanana.com/members/1994763"),
        ],
    },
];

/// The text of CREDITS.md.
pub fn markdown() -> String {
    let (s, m) = (SCRIPT, MOD);
    let mut out = format!(
        "# Credits\n\n\
         ## {}\n\n\
         This cursor set is based on the [{}]({}) by **[{}]({})** ({}). \
         It provided the 10 cursor frames and the frame-by-frame animation logic.\n\n\
         ## {}\n\n\
         The cursor art comes from [{}]({}), licensed [{}]({}). That license means you must give \
         credit, and you may not use the work commercially.\n\n\
         The team as listed on the mod's GameBanana page:\n",
        s.title, s.title, s.url, s.author, s.author_url, s.role, m.title, m.title, m.url, m.license, m.license_url,
    );
    for group in MOD_CREDITS {
        let _ = write!(out, "\n### {}\n\n", group.name); // writing to a String cannot fail
        for Person { name, role, url } in group.people {
            let _ = match url {
                Some(url) => writeln!(out, "- [{name}]({url}): {role}"),
                None => writeln!(out, "- {name}: {role}"),
            };
        }
    }
    out
}
