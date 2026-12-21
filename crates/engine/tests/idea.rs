//! Ideas: rules a build keeps, identity rules that leave other spells allowed, and the
//! cost of an idea as the difference of two searches.

use forever_engine::goal::{Goal, talents_legal};
use forever_engine::idea::{Dominant, Focus, MainTree};
use forever_engine::{
    Character, ClassData, EvalCache, IdeaOptions, ItemDb, Proficiency, optimize_idea,
};

fn real_data() -> ClassData {
    ClassData::from_json(include_str!("../../../data/priest/class.json"))
        .unwrap()
        .with_talents_json(include_str!("../../../data/priest/talents.json"))
        .unwrap()
}

/// A level 60 priest: Smite is 1000 Holy damage, Mind Blast 3000 Shadow damage on an 8
/// second cooldown, nothing misses or crits, mana never runs out. Two talents: Holy
/// Specialization (crit on Smite, Holy tree) and Shadow Focus (a Shadow tree decoy).
fn tiny() -> (ClassData, Character) {
    let mut d = real_data();
    d.values.get_mut("base_spell_crit_percent").unwrap().value = 0.0;
    d.values.get_mut("spell_min_miss_percent").unwrap().value = 0.0;
    for (id, dmg, cd) in [("smite", 1000.0, 0.0), ("mind_blast", 3000.0, 8.0)] {
        let a = &mut d.abilities.get_mut(id).unwrap().value;
        a.ranks.clear();
        a.min_damage = dmg;
        a.max_damage = dmg;
        a.sp_coefficient = 0.0;
        a.cooldown = cd;
        a.cast_time = 1.5;
        a.mana_cost = 0.0;
    }
    d.talents
        .as_mut()
        .unwrap()
        .talents
        .retain(|t| t.id == "holy_specialization" || t.id == "shadow_focus");
    let mut c = Character::from_json(
        r#"{"class":"priest","level":60,"mana":100000,"fight":{"target_armor":0,"iterations":20}}"#,
    )
    .unwrap();
    c.gear_hit_percent = 4.0;
    c.gear_crit_percent = 20.0;
    c.rotation = vec!["smite".into()];
    c.fight.duration_seconds = 60.0;
    c.talents = [("shadow_focus".to_string(), 5)].into();
    (d, c)
}

fn goal(json: &str) -> Goal {
    serde_json::from_str(json).unwrap()
}

fn idea(
    d: &ClassData,
    c: &Character,
    g: &Goal,
    cache: &mut EvalCache,
) -> forever_engine::IdeaResult {
    optimize_idea(
        d,
        c,
        None,
        None,
        g,
        &IdeaOptions {
            rule_costs: true,
            ..Default::default()
        },
        &mut |_, _| {},
        cache,
    )
    .unwrap()
}

fn share(r: &forever_engine::GoalResult, school: &str) -> f64 {
    r.by_school
        .iter()
        .find(|g| g.name == school)
        .map_or(0.0, |g| g.share_percent)
}

#[test]
fn a_forbidden_ability_and_a_forbidden_talent_are_never_chosen() {
    let (d, c) = tiny();
    let g = goal(
        r#"{"constraints":{"class":"priest","forbid":{"abilities":["mind_blast"],"talents":["holy_specialization"]}}}"#,
    );
    let r = idea(&d, &c, &g, &mut EvalCache::new(0));
    assert!(
        !r.with_idea
            .build
            .rotation
            .contains(&"mind_blast".to_string())
    );
    assert!(
        !r.with_idea
            .build
            .talents
            .contains_key("holy_specialization")
    );
    assert!(r.with_idea.constraints_ok.iter().all(|k| k.ok));
    assert_eq!(r.with_idea.constraints_ok.len(), 2);
    // The unconstrained search is better: Mind Blast and the crit talent add damage.
    assert!(r.unconstrained.dps_after >= r.with_idea.dps_after);
    assert!(
        r.unconstrained
            .build
            .rotation
            .contains(&"mind_blast".to_string())
    );
    assert!(r.cost_dps > 0.0);
}

#[test]
fn a_forbidden_tree_stays_empty_and_a_required_ability_stays_in() {
    let (d, mut c) = tiny();
    c.talents = [("shadow_focus".to_string(), 5)].into();
    let g = goal(
        r#"{"constraints":{"class":"priest","forbid":{"trees":["Shadow Magic"]},"require":{"abilities":["mind_blast"]}}}"#,
    );
    let r = idea(&d, &c, &g, &mut EvalCache::new(0));
    assert!(!r.with_idea.build.talents.contains_key("shadow_focus"));
    assert!(
        r.with_idea
            .build
            .rotation
            .contains(&"mind_blast".to_string())
    );
    assert!(talents_legal(
        &d,
        &Character {
            talents: r.with_idea.build.talents.clone(),
            ..c
        }
    ));
}

#[test]
fn only_schools_and_the_tree_cap_hold() {
    let (d, c) = tiny();
    let g = goal(
        r#"{"constraints":{"class":"priest","only_schools":["holy"],"max_points_in_tree":{"holy":0}}}"#,
    );
    let r = idea(&d, &c, &g, &mut EvalCache::new(0));
    assert!((share(&r.with_idea, "holy") - 100.0).abs() < 1e-9);
    assert!(
        !r.with_idea
            .build
            .talents
            .contains_key("holy_specialization")
    );
    assert!(r.with_idea.constraints_ok.iter().all(|k| k.ok));
}

/// The identity is Holy, not "no Shadow": Mind Blast stays in the rotation because it
/// raises DPS and Holy is still the main school; forbidding Shadow outright does worse.
#[test]
fn an_identity_allows_a_filler_spell_that_raises_dps() {
    let (d, c) = tiny();
    let id = Goal {
        constraints: forever_engine::goal::Constraints {
            class: Some("priest".into()),
            main_tree: Some(MainTree {
                tree: "holy".into(),
                min_points: 1,
            }),
            dominant_school: Some(Dominant {
                school: "holy".into(),
                min_share_percent: 50.0,
            }),
            ..Default::default()
        },
        ..Default::default()
    };
    let r = idea(&d, &c, &id, &mut EvalCache::new(0));
    let b = &r.with_idea.build;
    assert!(
        b.rotation.contains(&"mind_blast".to_string()),
        "{:?}",
        b.rotation
    );
    assert!(share(&r.with_idea, "shadow") > 0.0);
    assert!(share(&r.with_idea, "holy") >= 50.0);
    assert!(b.talents.get("holy_specialization").copied().unwrap_or(0) >= 1);
    assert!(r.with_idea.constraints_ok.iter().all(|k| k.ok));
    let purist = goal(
        r#"{"constraints":{"class":"priest","main_tree":{"tree":"holy","min_points":1},"forbid":{"schools":["shadow"]}}}"#,
    );
    let p = idea(&d, &c, &purist, &mut EvalCache::new(0));
    assert_eq!(share(&p.with_idea, "shadow"), 0.0);
    assert!(r.with_idea.dps_after > p.with_idea.dps_after);
}

#[test]
fn a_focus_must_reach_its_share() {
    let (d, c) = tiny();
    let g = Goal {
        focus: Some(Focus {
            schools: vec!["shadow".into()],
            kinds: vec![],
            min_share_percent: 20.0,
        }),
        ..Default::default()
    };
    let r = idea(&d, &c, &g, &mut EvalCache::new(0));
    assert!(share(&r.with_idea, "shadow") >= 20.0);
    assert!(r.with_idea.constraints_ok.iter().all(|k| k.ok));
    assert!(r.unconstrained.dps_after >= r.with_idea.dps_after);
}

#[test]
fn the_cost_is_the_difference_of_the_two_runs() {
    let (d, c) = tiny();
    let g = goal(
        r#"{"constraints":{"class":"priest","forbid":{"abilities":["mind_blast"],"talents":["holy_specialization"]}}}"#,
    );
    let r = idea(&d, &c, &g, &mut EvalCache::new(0));
    assert_eq!(
        r.cost_dps,
        r.unconstrained.dps_after - r.with_idea.dps_after
    );
    assert!((r.cost_percent - 100.0 * r.cost_dps / r.unconstrained.dps_after).abs() < 1e-9);
    assert_eq!(r.rule_costs.len(), 2);
    for k in &r.rule_costs {
        assert_eq!(k.cost_dps, k.dps_without - r.with_idea.dps_after);
    }
    // Sorted, the dearest rule first.
    assert!(r.rule_costs[0].cost_dps >= r.rule_costs[1].cost_dps);
}

#[test]
fn many_rules_skip_the_per_rule_runs() {
    let (d, c) = tiny();
    let g = goal(
        r#"{"constraints":{"class":"priest","forbid":{"abilities":["a1","a2","a3","a4","a5"],"talents":["t1","t2","t3","t4"]}}}"#,
    );
    let r = idea(&d, &c, &g, &mut EvalCache::new(0));
    assert!(r.rule_costs.is_empty() && r.rule_costs_skipped.is_some());
}

#[test]
fn same_result_every_time_with_or_without_the_cache() {
    let (d, c) = tiny();
    let g = goal(
        r#"{"constraints":{"class":"priest","main_tree":{"tree":"holy"},"dominant_school":{"school":"holy"}}}"#,
    );
    let run = |cache: &mut EvalCache| {
        let mut v = serde_json::to_value(idea(&d, &c, &g, cache)).unwrap();
        v.as_object_mut().unwrap().remove("seconds");
        for k in ["with_idea", "unconstrained"] {
            v[k].as_object_mut().unwrap().remove("seconds");
        }
        v
    };
    let a = run(&mut EvalCache::new(0));
    let b = run(&mut EvalCache::new(0));
    let mut cache = EvalCache::new(4096);
    let cold = run(&mut cache);
    let warm = run(&mut cache);
    assert_eq!(a, b);
    assert_eq!(a, cold);
    assert_eq!(cold, warm);
}

#[test]
fn gear_rules_take_items_off() {
    let db = ItemDb::from_json(
        r#"{"items":[
            {"id":1,"name":"Epic Staff","slot":"Two-Hand","type":"Staff","quality":4},
            {"id":2,"name":"Blue Ring","slot":"Finger","quality":3},
            {"id":3,"name":"Epic Ring","slot":"Finger","quality":4},
            {"id":4,"name":"Green Cap","slot":"Head","quality":2}]}"#,
    )
    .unwrap();
    let c = Character::from_json(
        r#"{"class":"priest","level":60,"gear":{"Main Hand":1,"Finger 1":2,"Finger 2":3,"Head":4}}"#,
    )
    .unwrap();
    let g = goal(
        r#"{"constraints":{"forbid":{"item_types":["Two-Hand"],"gear_slots":["Head"]},"max_item_quality":3}}"#,
    );
    let (out, removed) = g.filter_gear(&c, &db);
    assert_eq!(removed.len(), 3, "{removed:?}");
    assert_eq!(out.gear.keys().collect::<Vec<_>>(), vec!["Finger 1"]);
}

#[test]
fn the_shipped_ideas_parse_and_name_a_class() {
    let all = Goal::presets_from_json(include_str!("../../../data/ideas.json")).unwrap();
    for id in [
        "holy_priest",
        "holy_purist",
        "no_pet_hunter",
        "fire_only_mage",
        "no_poison_rogue",
        "bleed_rogue",
        "melee_only_shaman",
    ] {
        assert!(all[id].constraints.class.is_some(), "{id}");
    }
    // The identity preset is not the purist one.
    assert!(all["holy_priest"].constraints.forbid.schools.is_empty());
    assert!(!all["holy_purist"].constraints.forbid.schools.is_empty());
}

/// The item 1 (spell damage 10) is worn; the best legal gear is the set (two pieces, 30 and
/// a 100 bonus) over the better single hat, the off hand pair over the staff, and one of the
/// unique ring. The epic, the plate hat and the level 70 item are out of reach.
#[test]
fn the_gear_search_finds_sets_and_pairs_and_keeps_the_gear_rules() {
    let (mut d, c) = tiny();
    let smite = &mut d.abilities.get_mut("smite").unwrap().value;
    smite.sp_coefficient = 1.0;
    let c = Character {
        rotation: vec!["smite".into()],
        gear: [("Head".to_string(), 1)].into(),
        ..c
    };
    let db = ItemDb::from_json(
        r#"{"items":[
            {"id":1,"name":"Old Cap","slot":"Head","type":"Cloth","quality":3,"stats":{"spell_damage":10}},
            {"id":2,"name":"Good Cap","slot":"Head","type":"Cloth","quality":3,"stats":{"spell_damage":40}},
            {"id":3,"name":"Set Cap","slot":"Head","type":"Cloth","quality":3,"stats":{"spell_damage":15}},
            {"id":4,"name":"Set Robe","slot":"Chest","type":"Cloth","quality":3,"stats":{"spell_damage":15}},
            {"id":5,"name":"Good Robe","slot":"Chest","type":"Cloth","quality":3,"stats":{"spell_damage":40}},
            {"id":6,"name":"Epic Robe","slot":"Chest","type":"Cloth","quality":4,"stats":{"spell_damage":900}},
            {"id":7,"name":"Plate Helm","slot":"Head","type":"Plate","quality":3,"stats":{"spell_damage":900}},
            {"id":8,"name":"Later Cap","slot":"Head","type":"Cloth","quality":3,"required_level":70,"stats":{"spell_damage":900}},
            {"id":9,"name":"Staff","slot":"Two-Hand","type":"Staff","quality":3,"stats":{"spell_damage":50}},
            {"id":10,"name":"Mace","slot":"Main Hand","type":"Mace","quality":3,"stats":{"spell_damage":40}},
            {"id":11,"name":"Orb","slot":"Held In Off-hand","quality":3,"stats":{"spell_damage":40}},
            {"id":12,"name":"Ring","slot":"Finger","quality":3,"unique":true,"stats":{"spell_damage":20}}],
          "sets":[{"id":1,"name":"Set","items":[3,4],"bonuses":[{"pieces":2,"stats":{"spell_damage":100}}]}],
          "enchants":[
            {"name":"Chest Power","slots":["Chest"],"stats":{"spell_damage":5}},
            {"name":"Chest Might","slots":["Chest"],"stats":{"spell_damage":25}}]}"#,
    )
    .unwrap();
    let options = IdeaOptions {
        gear: Some(
            Proficiency::from_classes_json(include_str!("../../../data/classes.json"), "priest")
                .unwrap(),
        ),
        rule_costs: false,
    };
    let g = goal(r#"{"constraints":{"class":"priest","max_item_quality":3}}"#);
    let mut steps = Vec::new();
    let r = optimize_idea(
        &d,
        &c,
        Some(&db),
        None,
        &g,
        &options,
        &mut |a, b| steps.push((a, b)),
        &mut EvalCache::new(0),
    )
    .unwrap();
    let worn: Vec<(&str, u32)> = r
        .with_idea
        .gear
        .iter()
        .map(|p| (p.slot.as_str(), p.item))
        .collect();
    assert!(worn.contains(&("Head", 3)), "{worn:?}");
    assert!(worn.contains(&("Chest", 4)), "{worn:?}");
    assert!(worn.contains(&("Main Hand", 10)), "{worn:?}");
    assert!(worn.contains(&("Off Hand", 11)), "{worn:?}");
    assert_eq!(worn.iter().filter(|w| w.1 == 12).count(), 1);
    let found = r.with_idea.character.as_ref().unwrap();
    assert_eq!(found.enchants["Chest"], "Chest Might");
    // The quality cap is the only rule: without it the epic robe is worn.
    assert!(r.unconstrained.gear.iter().any(|p| p.item == 6));
    assert!(r.cost_dps > 0.0);
    assert!(steps.windows(2).all(|w| w[0].0 <= w[1].0) && steps.iter().all(|s| s.0 <= s.1));
}

/// The real priest: a looser set of rules never comes out worse than the idea itself.
#[test]
fn no_rule_has_a_negative_cost() {
    let mut c =
        Character::from_json(include_str!("../../../examples/night-elf-priest-60.json")).unwrap();
    c.buffs.clear();
    c.fight.iterations = 100;
    let all = Goal::presets_from_json(include_str!("../../../data/ideas.json")).unwrap();
    let r = idea(
        &real_data(),
        &c,
        &all["holy_priest"],
        &mut EvalCache::new(4096),
    );
    assert_eq!(r.rule_costs.len(), 2);
    for k in &r.rule_costs {
        assert!(k.cost_dps >= 0.0, "{k:?}");
        assert!(k.dps_without <= r.unconstrained.dps_after, "{k:?}");
    }
    assert!(r.cost_dps >= 0.0);
}
