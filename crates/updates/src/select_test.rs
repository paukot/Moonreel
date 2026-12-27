// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;

use moonreel_common::pack::Verdict;

use crate::manifest::EntryState::{self, Current, Revoked, Superseded};
use crate::select::{Asked, Installed, Listed, Step, Untested, World};

const OLD: &str = "bundled";
const NEW: &str = "new";
const PASSED: Option<Verdict> = Some(Verdict::Passed);
const FAILED: Option<Verdict> = Some(Verdict::Failed);
const UNCLEAR: Option<Verdict> = Some(Verdict::Unclear);

fn entry(id: &str, state: EntryState, released_at: i64) -> Listed {
    Listed {
        id: id.into(),
        state,
        released_at,
        fits: true,
        script: format!("script of {id}"),
    }
}

fn copy(id: &str, test: Option<Verdict>, activated_at: Option<i64>) -> Installed {
    Installed {
        id: id.into(),
        intact: true,
        test,
        test_is_due: true,
        activated_at,
    }
}

/// The bundled pack is active, and the list has a newer one that is not installed.
fn world() -> World {
    World {
        listed: Some(vec![entry(OLD, Superseded, 5), entry(NEW, Current, 6)]),
        bundled: entry(OLD, Current, 5),
        installed: vec![copy(OLD, None, Some(1))],
        active: Some(OLD.into()),
        untested: None,
        works: true,
        pin: None,
        by_itself: true,
        asked: Asked::Timer,
        tested: false,
        tried_install: false,
        refused: HashSet::new(),
    }
}

/// The same with the newer one installed.
fn with_new(test: Option<Verdict>) -> World {
    World {
        installed: vec![copy(OLD, None, Some(1)), copy(NEW, test, None)],
        ..world()
    }
}

fn listed(old: EntryState, new: EntryState) -> Option<Vec<Listed>> {
    Some(vec![entry(OLD, old, 5), entry(NEW, new, 6)])
}

/// The table in docs/12-updates.md, Choosing a pack.
#[test]
fn the_table() {
    let activate = |id: &str| Step::Activate(id.into());
    let update = || Step::Update(NEW.into());
    let install = || Step::Install(NEW.into());
    let test = || Step::Test(NEW.into());
    let offer = || Step::Offer(NEW.into());
    let new_is_active = || World {
        active: Some(NEW.into()),
        ..with_new(PASSED)
    };
    let pinned = |world: World| World {
        pin: Some(NEW.into()),
        ..world
    };
    // The bundled pack is revoked, and it was the only one.
    let nothing_usable = || World {
        listed: listed(Revoked, Current),
        ..world()
    };
    let stopped = || World {
        active: None,
        ..nothing_usable()
    };
    let rows: Vec<(&str, World, Step)> = vec![
        // The pin
        (
            "a pinned pack is revoked",
            pinned(World {
                listed: listed(Superseded, Revoked),
                ..new_is_active()
            }),
            Step::Unpin(NEW.into()),
        ),
        (
            "a pinned pack is not listed any more",
            pinned(World {
                listed: Some(vec![entry(OLD, Current, 5)]),
                ..new_is_active()
            }),
            Step::Unpin(NEW.into()),
        ),
        (
            "a pinned pack does not fit the app any more",
            pinned(World {
                listed: Some(vec![Listed {
                    fits: false,
                    ..entry(NEW, Current, 6)
                }]),
                ..new_is_active()
            }),
            Step::Unpin(NEW.into()),
        ),
        (
            "a pinned pack is used",
            pinned(with_new(FAILED)),
            activate(NEW),
        ),
        (
            "a pinned pack is in use",
            pinned(new_is_active()),
            Step::Rest,
        ),
        (
            "a pin holds back a newer pack",
            World {
                pin: Some(OLD.into()),
                ..with_new(PASSED)
            },
            Step::Rest,
        ),
        (
            "a pinned signed pack waits while there is no list",
            pinned(World {
                listed: None,
                ..new_is_active()
            }),
            activate(OLD),
        ),
        (
            "and rests then",
            pinned(World {
                listed: None,
                ..with_new(PASSED)
            }),
            Step::Rest,
        ),
        (
            "a pinned pack is missing, also with updates off",
            pinned(World {
                by_itself: false,
                ..world()
            }),
            install(),
        ),
        (
            "a pinned pack is missing, behind the user",
            pinned(World {
                asked: Asked::SourceInUse,
                ..world()
            }),
            Step::Rest,
        ),
        // The active pack may not run
        (
            "the first start without a list",
            World {
                listed: None,
                active: None,
                ..world()
            },
            activate(OLD),
        ),
        (
            "the active pack is revoked, with updates off",
            World {
                listed: listed(Superseded, Revoked),
                by_itself: false,
                ..new_is_active()
            },
            activate(OLD),
        ),
        (
            "the active pack is damaged",
            World {
                installed: vec![
                    copy(OLD, None, Some(1)),
                    Installed {
                        intact: false,
                        ..copy(NEW, PASSED, Some(2))
                    },
                ],
                ..new_is_active()
            },
            activate(OLD),
        ),
        (
            "nothing usable is installed, and the revoked pack still runs",
            nothing_usable(),
            Step::Stop,
        ),
        (
            "the same, with updates off",
            World {
                by_itself: false,
                ..nothing_usable()
            },
            Step::Stop,
        ),
        (
            "the same, behind the user",
            World {
                asked: Asked::SourceInUse,
                ..nothing_usable()
            },
            Step::Stop,
        ),
        ("nothing usable is installed", stopped(), install()),
        (
            "nothing usable is installed, with updates off",
            World {
                by_itself: false,
                ..stopped()
            },
            offer(),
        ),
        (
            "nothing usable is installed, behind the user",
            World {
                asked: Asked::SourceInUse,
                ..stopped()
            },
            Step::Rest,
        ),
        (
            "nothing usable is installed, and the banner comes up",
            World {
                asked: Asked::Banner,
                ..stopped()
            },
            Step::Rest,
        ),
        (
            "everything is revoked",
            World {
                listed: listed(Revoked, Revoked),
                ..stopped()
            },
            Step::Rest,
        ),
        (
            "the only successor could not be installed",
            World {
                tried_install: true,
                ..stopped()
            },
            Step::Rest,
        ),
        // A newer pack
        ("the active pack is the newest", new_is_active(), Step::Rest),
        ("a new pack", world(), install()),
        (
            "a new pack, with updates off",
            World {
                by_itself: false,
                ..world()
            },
            offer(),
        ),
        (
            "a new pack, with updates off, and the user wants it",
            World {
                by_itself: false,
                asked: Asked::Install(NEW.into()),
                ..world()
            },
            install(),
        ),
        (
            "the installation has failed in this run",
            World {
                tried_install: true,
                ..world()
            },
            Step::Rest,
        ),
        (
            "a new pack, behind the user",
            World {
                asked: Asked::SourceInUse,
                ..world()
            },
            Step::Rest,
        ),
        (
            "a new pack, and the banner comes up",
            World {
                asked: Asked::Banner,
                works: false,
                ..world()
            },
            Step::Rest,
        ),
        ("not tested, on the timer", with_new(None), Step::Rest),
        (
            "not tested, and the banner comes up",
            World {
                asked: Asked::Banner,
                works: false,
                ..with_new(None)
            },
            update(),
        ),
        ("no result, on the timer", with_new(UNCLEAR), Step::Rest),
        (
            "not tested, on the timer, and the current one does not work",
            World {
                works: false,
                ..with_new(None)
            },
            update(),
        ),
        (
            "not tested, behind the user",
            World {
                asked: Asked::SourceInUse,
                ..with_new(None)
            },
            test(),
        ),
        (
            "not tested, on a click",
            World {
                asked: Asked::Click,
                ..with_new(None)
            },
            test(),
        ),
        ("passed", with_new(PASSED), update()),
        ("failed", with_new(FAILED), Step::Rest),
        (
            "failed, and the current one does not work",
            World {
                works: false,
                ..with_new(FAILED)
            },
            update(),
        ),
        (
            "failed before, on a click, and the current one does not work",
            World {
                works: false,
                asked: Asked::Click,
                ..with_new(FAILED)
            },
            test(),
        ),
        (
            "failed again, and the current one does not work",
            World {
                works: false,
                asked: Asked::Click,
                tested: true,
                ..with_new(FAILED)
            },
            update(),
        ),
        (
            "failed before, on a click",
            World {
                asked: Asked::Click,
                ..with_new(FAILED)
            },
            test(),
        ),
        (
            "failed before, behind the user",
            World {
                asked: Asked::SourceInUse,
                ..with_new(FAILED)
            },
            Step::Rest,
        ),
        (
            "no result again",
            World {
                asked: Asked::Click,
                tested: true,
                ..with_new(UNCLEAR)
            },
            Step::Rest,
        ),
        (
            "no result a moment ago, behind the user",
            World {
                asked: Asked::SourceInUse,
                installed: vec![
                    copy(OLD, None, Some(1)),
                    Installed {
                        test_is_due: false,
                        ..copy(NEW, UNCLEAR, None)
                    },
                ],
                ..world()
            },
            Step::Rest,
        ),
        (
            "the newest pack needs a newer app",
            World {
                listed: Some(vec![
                    entry(OLD, Current, 5),
                    Listed {
                        fits: false,
                        ..entry(NEW, Current, 6)
                    },
                ]),
                ..world()
            },
            Step::Rest,
        ),
        (
            "an older pack is current again",
            World {
                listed: listed(Current, Superseded),
                installed: vec![copy(OLD, PASSED, Some(1)), copy(NEW, PASSED, Some(2))],
                active: Some(NEW.into()),
                ..world()
            },
            Step::Update(OLD.into()),
        ),
        (
            "the engine did not take it in this run",
            World {
                refused: HashSet::from([NEW.into()]),
                ..with_new(PASSED)
            },
            Step::Rest,
        ),
    ];
    for (name, world, step) in rows {
        assert_eq!(world.next(), step, "{name}");
    }
}

#[test]
fn an_untested_pack_gives_way() {
    let untested = |script: &str, accepted_after, is_revoked| World {
        active: Some("untested-1".into()),
        untested: Some(Untested {
            script: script.into(),
            accepted_after: Some(accepted_after),
            is_revoked,
        }),
        by_itself: false,
        ..with_new(None)
    };
    let update = Step::Update(NEW.into());

    // Nothing has come out since.
    assert_eq!(untested("x", 6, false).next(), Step::Rest);
    assert_eq!(untested("x", 5, false).next(), update);
    assert_eq!(untested("script of new", 6, false).next(), update);
    let not_installed = World {
        installed: world().installed,
        ..untested("x", 5, false)
    };
    assert_eq!(not_installed.next(), Step::Install(NEW.into()));

    let withdrawn = untested("x", 6, true);
    assert_eq!(withdrawn.next(), Step::Activate(NEW.into()));
    assert_eq!(withdrawn.withdrawn(), Some(&"untested-1".to_owned()));
}

#[test]
fn the_newest_pack_waits_for_the_user_unless_it_is_in_use() {
    let waiting = |world: World| world.waiting().map(|entry| entry.id.clone());
    let new = Some(NEW.to_string());
    assert_eq!(waiting(world()), new);
    assert_eq!(waiting(with_new(FAILED)), new);
    let pinned = World {
        pin: Some(OLD.into()),
        ..with_new(None)
    };
    assert_eq!(waiting(pinned), new);
    let in_use = World {
        active: Some(NEW.into()),
        ..with_new(PASSED)
    };
    assert_eq!(waiting(in_use), None);
    // The state counts and not the date: the list went back to the older one.
    let taken_back = World {
        listed: listed(Current, Superseded),
        active: Some(NEW.into()),
        ..with_new(PASSED)
    };
    assert_eq!(waiting(taken_back), Some(OLD.into()));

    // The engine has refused the pack that comes with the app. Only a repair helps then.
    let without_engine = |new| World {
        listed: listed(Current, new),
        active: None,
        ..world()
    };
    assert_eq!(waiting(without_engine(Superseded)), None);
    assert_eq!(waiting(without_engine(Current)), new);

    let untested = |accepted_after| World {
        active: Some("untested".into()),
        untested: Some(Untested {
            script: "another script".into(),
            accepted_after: Some(accepted_after),
            is_revoked: false,
        }),
        ..world()
    };
    assert_eq!(waiting(untested(5)), new);
    assert_eq!(waiting(untested(6)), None);
}

#[test]
fn a_way_back_is_kept() {
    let of = |ids: &[&str], active: &str| World {
        listed: Some(
            (0..)
                .zip(ids)
                .map(|(at, id)| entry(id, Superseded, 10 + at))
                .chain([entry(NEW, Current, 20)])
                .collect(),
        ),
        installed: (1..)
            .zip(ids)
            .map(|(at, id)| copy(id, PASSED, Some(at)))
            .chain([copy(NEW, None, None), copy(OLD, None, None)])
            .collect(),
        active: Some(active.into()),
        ..world()
    };
    // The one before, the newest and the bundled one stay.
    assert_eq!(of(&["a", "b", "c"], "c").obsolete(), ["a"]);
    let pinned = World {
        pin: Some("a".into()),
        ..of(&["a", "b", "c"], "c")
    };
    assert_eq!(pinned.obsolete(), Vec::<String>::new());
}

// Every small world. What is allowed is worked out here again, from the facts alone.

fn may_run(world: &World, id: &str) -> bool {
    match world.listed.iter().flatten().find(|entry| entry.id == id) {
        Some(entry) => entry.state != Revoked && entry.fits,
        None => id == OLD,
    }
}

fn is_sound(world: &World, id: &str) -> bool {
    may_run(world, id)
        && world
            .installed
            .iter()
            .any(|copy| copy.id == id && copy.intact)
}

/// Every way the world can answer a step.
fn after(world: &World, step: &Step) -> Vec<World> {
    let activated = |id: &String, works| {
        let mut next = world.clone();
        let last = next.installed.iter().filter_map(|copy| copy.activated_at);
        let at = last.max().unwrap_or(0) + 1;
        for copy in next.installed.iter_mut().filter(|copy| copy.id == *id) {
            copy.activated_at = Some(at);
        }
        (next.active, next.works) = (Some(id.clone()), works);
        next
    };
    let refused = |id: &String| {
        let mut next = world.clone();
        next.refused.insert(id.clone());
        next
    };
    match step {
        Step::Unpin(_) => vec![World {
            pin: None,
            ..world.clone()
        }],
        Step::Activate(id) | Step::Update(id) => {
            vec![activated(id, true), activated(id, false), refused(id)]
        }
        Step::Install(id) => {
            let failed = World {
                tried_install: true,
                ..world.clone()
            };
            let mut done = failed.clone();
            done.installed.retain(|copy| copy.id != *id);
            done.installed.push(copy(id, None, None));
            done.refused.remove(id);
            vec![failed, done]
        }
        Step::Test(id) => [PASSED, FAILED, UNCLEAR]
            .into_iter()
            .map(|test| {
                let mut next = world.clone();
                next.tested = true;
                for copy in next.installed.iter_mut().filter(|copy| copy.id == *id) {
                    copy.test = test;
                }
                next
            })
            .collect(),
        Step::Stop => vec![World {
            active: None,
            ..world.clone()
        }],
        Step::Offer(_) | Step::Rest => Vec::new(),
    }
}

fn check(world: &World, depth: usize) {
    let step = world.next();
    let place = || format!("{step:?} in {world:#?}");
    assert!(depth < 10, "does not end: {}", place());
    let wanted = |id: &String| {
        world.by_itself
            || world.pin.as_ref() == Some(id)
            || world.asked == Asked::Install(id.clone())
    };
    let active_is_sound = world
        .active
        .as_ref()
        .is_some_and(|active| is_sound(world, active) && !world.refused.contains(active));
    let nothing_unsound_runs = active_is_sound || world.active.is_none();
    match &step {
        Step::Activate(id) | Step::Update(id) => {
            assert!(is_sound(world, id), "{}", place());
            assert!(!world.refused.contains(id), "{}", place());
            if active_is_sound {
                assert!(wanted(id), "{}", place());
                let copy = world.installed.iter().find(|copy| copy.id == *id).unwrap();
                let is_better = copy.test == PASSED || !world.works;
                assert!(is_better || world.pin.as_ref() == Some(id), "{}", place());
            }
        }
        Step::Install(id) => {
            assert!(may_run(world, id) && wanted(id), "{}", place());
            assert!(!world.tried_install, "{}", place());
            assert!(nothing_unsound_runs, "{}", place());
            let may_download = ![Asked::SourceInUse, Asked::Banner].contains(&world.asked);
            assert!(may_download, "{}", place());
        }
        Step::Test(id) => {
            assert!(is_sound(world, id), "{}", place());
            let by_itself = [Asked::Timer, Asked::Banner].contains(&world.asked);
            assert!(!by_itself && !world.tested, "{}", place());
        }
        Step::Offer(_) | Step::Rest => assert!(nothing_unsound_runs, "{}", place()),
        Step::Stop => assert!(!active_is_sound && world.active.is_some(), "{}", place()),
        Step::Unpin(_) => {}
    }
    let sound_and_taken =
        |copy: &Installed| is_sound(world, &copy.id) && !world.refused.contains(&copy.id);
    if step == Step::Stop || step == Step::Rest && world.active.is_none() {
        assert!(!world.installed.iter().any(sound_and_taken), "{}", place());
    }
    if step == Step::Rest
        && let Some(pin) = world.pin.as_ref().filter(|pin| is_sound(world, pin))
    {
        let is_in_force = world.active.as_ref() == Some(pin) || world.refused.contains(pin);
        assert!(is_in_force, "{}", place());
    }
    for id in world.obsolete() {
        let is_needed = [&world.active, &world.pin].contains(&&Some(id.clone())) || id == OLD;
        assert!(!is_needed, "removes {id}: {}", place());
    }
    for next in after(world, &step) {
        check(&next, depth + 1);
    }
}

#[test]
fn every_small_world_ends_well() {
    let lists = [Current, Superseded, Revoked].into_iter().flat_map(|old| {
        let news = [Current, Superseded, Revoked].into_iter();
        news.flat_map(move |new| {
            [5, 4].map(move |released_at| {
                Some(vec![entry(OLD, old, 5), entry(NEW, new, released_at + 1)])
            })
        })
    });
    let not_fitting = Listed {
        fits: false,
        ..entry(NEW, Current, 6)
    };
    let lists: Vec<_> = lists
        .chain([None, Some(vec![]), Some(vec![not_fitting])])
        .collect();
    let damaged = Installed {
        intact: false,
        ..copy(NEW, PASSED, Some(2))
    };
    let mut copies = vec![None, Some(damaged)];
    for activated_at in [None, Some(2)] {
        copies.extend([None, PASSED, FAILED, UNCLEAR].map(|t| Some(copy(NEW, t, activated_at))));
    }
    let asked = [
        Asked::Timer,
        Asked::Banner,
        Asked::SourceInUse,
        Asked::Click,
        Asked::Install(NEW.into()),
    ];

    let mut count = 0;
    for listed in &lists {
        for new in &copies {
            for active in [None, Some(OLD), Some(NEW)] {
                for pin in [None, Some(OLD), Some(NEW)] {
                    for asked in &asked {
                        for flags in 0..4 {
                            let mut installed = vec![copy(OLD, None, Some(1))];
                            installed.extend(new.clone());
                            let world = World {
                                listed: listed.clone(),
                                installed,
                                active: active.map(Into::into),
                                pin: pin.map(Into::into),
                                asked: asked.clone(),
                                by_itself: flags & 1 == 0,
                                works: flags & 2 == 0,
                                ..world()
                            };
                            check(&world, 0);
                            count += 1;
                        }
                    }
                }
            }
        }
    }
    assert_eq!(count, 21 * 10 * 3 * 3 * 5 * 4);
}
