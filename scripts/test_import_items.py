"""Tests for import_items.py. Run: python3 -I -m unittest discover -s scripts -p 'test_import_items.py'
(from the repo root, or `cd scripts && python3 -I -m unittest`). Fixtures are snippets of real pages."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import import_items as m  # noqa: E402

FIX = os.path.join(os.path.dirname(os.path.abspath(__file__)), "fixtures")


def fixture(name):
    with open(os.path.join(FIX, name), encoding="utf-8") as f:
        return f.read()


def page_tooltip(name):
    r = m.parse_item_page(fixture(name))
    return r, m.parse_tooltip(r["forever"] or r["classic"])


class TooltipTests(unittest.TestCase):
    def test_armor_stats_equip_defense_and_set(self):
        r, t = page_tooltip("item_boots.html")
        self.assertEqual(r["verdict"], "changed")
        self.assertEqual(t["stats"], {"armor": 424, "stamina": 20, "strength": 9, "agility": 5, "defense": 2})
        self.assertEqual((t["slot"], t["type"], t["required_level"], t["set"]), ("Feet", "Plate", 54, "Battlegear of Valor"))
        self.assertNotIn("effects", t)  # the Equip line is mapped to defense; set bonuses are not stored

    def test_weapon_skill_and_effect(self):
        _, t = page_tooltip("item_mace.html")
        self.assertEqual(t["weapon"], {"min_damage": 53, "max_damage": 80, "speed": 2.2})
        self.assertEqual(t["stats"], {"skill_two_handed_mace": 1, "dodge_reduction_percent": 1})
        self.assertNotIn("effects", t)  # the line is now the dodge_reduction_percent stat

    def test_ranged_attack_power_and_unique(self):
        _, t = page_tooltip("item_musket.html")
        self.assertEqual(t["stats"]["ranged_attack_power"], 31)
        self.assertEqual((t["slot"], t["type"]), ("Ranged", "Gun"))
        self.assertEqual(t["weapon"]["speed"], 2.6)
        self.assertTrue(t["unique"])

    def test_reputation_line(self):
        _, t = page_tooltip("item_tabard.html")
        self.assertEqual(t["reputation"], ["The Defilers"])

    def test_hidden_item_uses_classic_tooltip(self):
        r = m.parse_item_page(fixture("item_hidden.html"))
        self.assertTrue(r["hidden"])
        self.assertIsNone(r["forever"])
        t = m.parse_tooltip(r["classic"])
        self.assertEqual(t["stats"], {"armor": 205, "intellect": 17, "spirit": 11, "stamina": 10})

    def test_classes_and_requirements(self):
        t = m.parse_tooltip(["Classes: Priest, Mage, Warlock", "Requires Level 60", "Requires Argent Dawn - Honored"])
        self.assertEqual(t["classes"], ["Priest", "Mage", "Warlock"])
        self.assertEqual(t["reputation"], ["Argent Dawn"])
        self.assertEqual(t["required_level"], 60)

    def test_equip_percent_and_spell_lines(self):
        t = m.parse_tooltip([
            "Equip: Improves your chance to hit by 1.0%.",
            "Equip: Improves your chance to get a critical strike by 1.0%.",
            "Equip: Increases your chance to Dodge an attack by 0.5%.",
            "Equip: Increases your chance to Parry an attack by 1.2%.",
            "Equip: Increases your chance to Block attacks with a shield by 1.0%.",
            "Equip: Increases the Block Value of your shield by 24.",
            "Equip: Restores 4 Mana per 5 sec.",
            "Equip: Increases damage and healing done by magical spells and effects by up to 5.",
            "Equip: Increases healing done by up to 15 and damage done by up to 5 for all magical spells and effects.",
            "+5 Shadow Resistance", "11 Block", "-20 Intellect"])
        self.assertEqual(t["stats"], {
            "hit_percent": 1, "crit_percent": 1, "dodge_percent": 0.5, "parry_percent": 1.2, "block_percent": 1,
            "block_value": 35, "mp5": 4, "spell_damage": 10, "healing": 20, "shadow_resistance": 5, "intellect": -20})

    def test_melee_and_ranged_crit_line(self):
        t = m.parse_tooltip(["Equip: Improves your chance to get a Critical Strike with Melee and Ranged attacks by 1.0%."])
        self.assertEqual(t["stats"], {"crit_percent": 1})

    def test_attack_power_forms(self):
        t = m.parse_tooltip(["Equip: +10 Attack Power.", "Equip: +18 Attack Power against Undead.",
                             "Equip: Increased Skinning +4.", "Equip: Increased Daggers +3."])
        # Attack power against a creature type is a stat of its own; only Skinning stays an effect.
        self.assertEqual(t["stats"], {"attack_power": 10, "attack_power_vs_undead": 18, "skill_dagger": 3})
        self.assertEqual(t["effects"], ["Equip: Increased Skinning +4."])

    def test_weapon_damage_and_zone_attack_power_lines(self):
        r = m.parse_tooltip(["Equip: +1 Weapon Damage.", "Equip: +14 Attack Power. This effect is tripled in Forest and Grassland areas."])
        self.assertEqual(r["stats"], {"weapon_damage": 1, "attack_power": 14})
        # The zone sentence stays as text (a utility effect), so the trinket keeps its place.
        self.assertEqual(r["effects"], ["Equip: +14 Attack Power. This effect is tripled in Forest and Grassland areas."])

    def test_set_bonus_stat_lines(self):
        # Set pages give the bonus without "Equip:"; parse_set_page adds it.
        t = m.parse_tooltip(["Equip: +15 Strength.", "Equip: Improves your chance to get a critical strike with melee attacks by 1.0%.",
                             "Equip: Increases your attack speed and casting speed by 1%.",
                             "Equip: Reduces the chance for your attacks to be dodged or parried by 2%.",
                             "Equip: Increases Attack Power against Beasts by 36."])
        self.assertEqual(t["stats"], {"strength": 15, "melee_crit_percent": 1, "haste_percent": 1,
                                      "dodge_reduction_percent": 2, "attack_power_vs_beast": 36})
        self.assertNotIn("effects", t)


class ProcTests(unittest.TestCase):
    RATE = {"item_id": 1, "spell_id": 7, "spell": "Wrath", "trigger": 2, "proc_chance": 101}

    def test_tooltip_chance_comes_first(self):
        p = m.make_proc("x", {"kind": "extra_attack", "chance_percent": 1, "extra_attacks": 1},
                        {**self.RATE, "procs_per_minute": 0.6}, "fc-site tooltip")
        self.assertEqual((p["chance_percent"], p["extra_attacks"], p["status"]), (1, 1, "sourced"))
        self.assertNotIn("procs_per_minute", p)

    def test_cmangos_rates(self):
        effect = {"kind": "damage_proc", "min_damage": 105, "max_damage": 147, "school": "nature"}
        self.assertEqual(m.make_proc("x", effect, {**self.RATE, "procs_per_minute": 0.8}, "t")["procs_per_minute"], 0.8)
        self.assertTrue(m.make_proc("x", effect, self.RATE, "t")["normalized"])
        self.assertEqual(m.make_proc("x", effect, {**self.RATE, "proc_chance": 5}, "t")["chance_percent"], 5)
        missing = m.make_proc("x", effect, None, "t")
        self.assertEqual((missing["normalized"], missing["status"]), (True, "placeholder"))

    def test_sort_effects(self):
        effects, proc, use = m.sort_effects(
            ["Chance on hit: Blasts a target for 160 to 250 Frost damage.",
             "Chance on hit: Blasts a target for 75 Frost damage.",
             "Use: Increases your melee and ranged attack power by 280. Effect lasts for 20 sec. (2 Min Cooldown)",
             "Equip: Increases damage done by Fire spells and effects by up to 20."], "x", None)
        # Only the first proc is simulated; the second stays a warning.
        self.assertEqual([e.get("simulated", False) for e in effects], [True, False, True, False])
        self.assertEqual((proc["min_damage"], use["attack_power"], use["cooldown"]), (160, 280, 120))
        effects, proc, _ = m.sort_effects(["Chance on hit: Blasts a target for 75 Frost damage."], "x", None, ranged=True)
        # A ranged weapon cmangos lacks: 3 per minute, like the Classic ranged-weapon procs.
        self.assertEqual((proc["procs_per_minute"], proc["status"]), (3, "placeholder"))

    def test_wand_school_damage_and_extra_damage(self):
        t = m.parse_tooltip(["Ranged\tWand", "65 - 122 Arcane Damage\tSpeed 1.60", "+ 5 - 10 Fire Damage"])
        self.assertEqual(t["weapon"]["school"], "Arcane")
        self.assertEqual(t["weapon"]["speed"], 1.6)
        self.assertEqual(t["weapon"]["extra_damage"], [{"school": "Fire", "min": 5, "max": 10}])

    def test_ammo_has_no_forever_dps(self):
        t = m.parse_tooltip(["Ammo\tArrow", "Damage set by hand\tSpeed 3.00"])
        self.assertNotIn("dps", t)
        self.assertEqual(m.parse_tooltip(["Ammo\tArrow", "11 - 12 Damage\tSpeed 3.00", "(3.8 damage per second)"])["dps"], 3.8)

    def test_chance_on_hit_and_use_are_effects(self):
        t = m.parse_tooltip(["Chance on hit: Blasts a target for 105 Frost damage.", "Use: Restores 900 mana."])
        self.assertEqual(len(t["effects"]), 2)
        self.assertEqual(t["stats"], {})


class UniqueTests(unittest.TestCase):
    """Forms the site uses (seen on real pages): Unique, Unique-Equipped, Unique (N)."""

    def test_unique(self):
        t = m.parse_tooltip(["Unique"])
        self.assertEqual((t["unique"], "unique_count" in t, "unique_category" in t), (True, False, False))

    def test_unique_equipped(self):
        t = m.parse_tooltip(["Unique-Equipped"])
        self.assertTrue(t["unique"])
        self.assertNotIn("unique_count", t)

    def test_unique_counted(self):
        t = m.parse_tooltip(["Unique (2)"])
        self.assertEqual((t["unique"], t["unique_count"]), (True, 2))

    def test_unique_category_form_is_supported(self):
        t = m.parse_tooltip(["Unique-Equipped: Gems (1)"])
        self.assertEqual((t["unique"], t["unique_count"], t["unique_category"]), (True, 1, "Gems"))


class PageTests(unittest.TestCase):
    def test_loot_page(self):
        name, bosses = m.parse_loot_page(fixture("dungeon_scholomance.html"))
        self.assertEqual(name, "Scholomance")
        kirtonos = [b for b in bosses if b["name"] == "Kirtonos the Herald"][0]
        self.assertEqual(kirtonos["items"][0]["i"], 16734)

    def test_quest_rows(self):
        rows = dict(m.parse_quest_rows(fixture("quests_scholomance.html")))
        self.assertEqual(rows["Dawn's Gambit"], [(15853, "windreaper"), (15854, "dancing-sliver")])
        self.assertEqual(rows["Krastinov's Bag of Horrors"], [])

    def test_list_page_strips_new_badge(self):
        entries = m.parse_list_page(fixture("list_1.html"))
        self.assertEqual(entries[0]["slot"], "Held In Off-hand")
        self.assertEqual(entries[0]["item_level"], 15)
        self.assertEqual(entries[-1]["slot"], "Shield")
        self.assertEqual(entries[-1]["item_level"], 56)


class SetTests(unittest.TestCase):
    def test_set_page_bonuses(self):
        s = m.parse_set_page(fixture("set_gladiator.html"))
        self.assertEqual((s["id"], s["name"]), (1, "The Gladiator"))
        self.assertEqual(s["items"][:2], [11726, 11728])
        self.assertEqual(len(s["items"]), 6)
        b = {x["pieces"]: x for x in s["bonuses"]}
        self.assertEqual(b[3]["stats"], {"attack_power": 20})
        self.assertEqual(b[5]["stats"], {"crit_percent": 1})
        self.assertEqual(b[2]["stats"], {})
        self.assertTrue(b[4]["effects"][0].startswith("Chance on hit to gain 5% attack speed"))


class EnchantTests(unittest.TestCase):
    def test_enchant_text(self):
        self.assertEqual(m.enchant_stats("+6 Intellect and +5 Spirit"), ({"intellect": 6, "spirit": 5}, None))
        self.assertEqual(m.enchant_stats("Healing Spells +35/Damage Spells +12"),
                         ({"healing": 35, "spell_damage": 12}, None))
        self.assertEqual(m.enchant_stats("All Stats +2")[0]["spirit"], 2)
        self.assertEqual(m.enchant_stats("Mana Regen 4 per 5 sec."), ({"mp5": 4}, None))
        self.assertEqual(m.enchant_stats("Beastslaying +6"), ({"weapon_damage_vs_beast": 6}, None))
        self.assertEqual(m.enchant_stats("Fishing +2"), ({}, "Fishing +2"))

    def test_enchanting_page(self):
        e = {x["name"]: x for x in m.parse_enchanting_page(fixture("prof_enchanting.html"))}
        self.assertEqual(e["Enchant Bracer - Inferior Stamina"]["stats"], {"stamina": 2})
        self.assertEqual(e["Enchant Bracer - Inferior Stamina"]["slots"], ["Wrist"])
        self.assertEqual(e["Enchant Cloak - Lesser Agility"]["stats"], {"agility": 3})
        crusader = e["Enchant Weapon - Crusader"]
        self.assertEqual(crusader["stats"], {})
        self.assertTrue(crusader["effect"].startswith("Often when attacking in melee"))
        self.assertEqual(e["Enchant Off-Hand - Wisdom"]["forever"], "new")

    def test_scopes(self):
        e = {x["name"]: x for x in m.parse_engineering_page(fixture("prof_engineering.html"))}
        self.assertEqual(sorted(e), ["Biznicks 247x128 Accurascope", "Sniper Scope"])
        self.assertEqual(e["Sniper Scope"]["stats"], {"weapon_damage": 7})
        self.assertEqual(e["Biznicks 247x128 Accurascope"]["stats"], {"hit_percent": 3})
        self.assertEqual(e["Sniper Scope"]["slots"], ["Ranged"])


class BuildTests(unittest.TestCase):
    """Each source type, through a small cache made of the fixtures."""

    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        d = cls.tmp.name

        def put(path, text):
            with open(m.cache_path(d, path), "w", encoding="utf-8") as f:
                f.write(text)

        put("/dungeons", '<a href="/dungeons/scholomance">x</a>')
        put("/dungeons/scholomance", fixture("dungeon_scholomance.html"))
        put("/raids", '<a href="/raids/onyxias-lair">x</a>')
        put("/raids/onyxias-lair", fixture("raid_onyxia.html"))
        put("/quests", '<a href="/quests/scholomance">x</a>')
        put("/quests/scholomance", fixture("quests_scholomance.html"))
        put("/item/15853/windreaper", fixture("item_insignia.html"))  # quest reward (an on-use trinket page stands in)
        put("/item/20131/battle-tabard-of-the-defilers", fixture("item_tabard.html"))
        put("/item/13950/detention-strap", fixture("item_hidden.html"))
        put("/professions/enchanting", fixture("prof_enchanting.html"))
        put("/professions/engineering", fixture("prof_engineering.html"))
        put("/sets", '<a href="/sets/1/the-gladiator">x</a>')
        put("/sets/1/the-gladiator", fixture("set_gladiator.html"))
        out = os.path.join(d, "items.json")
        m.build(d, out)
        with open(out, encoding="utf-8") as f:
            out = json.load(f)
        cls.items = {i["id"]: i for i in out["items"]}
        cls.sets = out["sets"]
        cls.enchants = out["enchants"]

    @classmethod
    def tearDownClass(cls):
        cls.tmp.cleanup()

    def test_enchants_are_written(self):
        self.assertEqual(len(self.enchants), 6)

    def test_a_set_without_a_kept_item_is_left_out(self):
        # The Gladiator pieces have no fixture source, so they and their set are left out.
        self.assertEqual(self.sets, [])

    def test_dungeon_source(self):
        self.assertEqual(self.items[16734]["sources"], [{"type": "dungeon", "dungeon": "Scholomance", "boss": "Kirtonos the Herald"}])
        self.assertEqual(self.items[16734]["status"], "sourced")

    def test_raid_source(self):
        raid = [i for i in self.items.values() if i["sources"] and i["sources"][0]["type"] == "raid"]
        self.assertTrue(raid)
        self.assertEqual(raid[0]["sources"][0]["raid"], "Onyxia's Lair")
        self.assertEqual(raid[0]["sources"][0]["boss"], "Onyxia")

    def test_quest_source(self):
        self.assertEqual(self.items[15853]["sources"], [{"type": "quest", "quest": "Dawn's Gambit"}])

    def test_plain_white_or_green_item_is_dropped(self):
        # The Defilers tabard has no stats and no effect: not worth keeping.
        self.assertNotIn(20131, self.items)

    def test_an_item_without_a_source_is_left_out(self):
        # Detention Strap: hidden in Forever and on no fixture loot table, quest or recipe.
        self.assertNotIn(13950, self.items)

    def test_blood_of_innocents_quest_item_dropped(self):
        self.assertNotIn(13523, self.items)


class CraftedTests(unittest.TestCase):
    def test_a_recipe_link_marks_the_item_crafted(self):
        chunk = json.dumps('{"formula":{"id":12701,"q":2},"source":{"skill":270},"favorHref":"/professions/blacksmithing#favor"}')[1:-1]
        page = '<script>self.__next_f.push([1,"' + chunk + '"])</script>'
        self.assertEqual(m.parse_item_page(page)["crafted"], "blacksmithing")
        self.assertIsNone(m.parse_item_page(fixture("item_boots.html"))["crafted"])


class FetchTests(unittest.TestCase):
    def test_disallowed_paths(self):
        with tempfile.TemporaryDirectory() as d:
            f = m.Fetcher(d)
            for p in ("/api/items", "/search?q=a", "/spell/1", "/admin"):
                with self.assertRaises(ValueError):
                    f.get(p)
            self.assertEqual(f.requests, 0)


if __name__ == "__main__":
    unittest.main()


class FromBlockTests(unittest.TestCase):
    def test_vendor_quartermaster_and_creature_drops_are_sources(self):
        page = ('<section class="it-from" aria-labelledby="h-from"><h2 id="h-from">Where it comes from</h2>'
                '<div class="it-from-group"><h3>Sold by a vendor</h3><ul><li><b>Thanthaldis Snowgleam</b><span>Alterac Mountains<!-- --> <!-- -->(<!-- -->39.5<!-- -->, <!-- -->81.8<!-- -->)</span><em>75g</em></li></ul></div>'
                '<div class="it-from-group"><h3>Sold by a quartermaster</h3><ul><li><b>Zippie</b><span>Everlook, Winterspring. At Honored with Everlook</span></li></ul></div>'
                '<div class="it-from-group"><h3>Creature drop</h3><ul><li><b>Creature drop</b><span>Uldaman</span></li></ul></div>'
                '<div class="it-from-group"><h3>Dungeon drop, in Classic</h3><ul><li><a href="/dungeons/x">Boss</a><span>Naxxramas</span></li></ul></div>'
                '</section>')
        self.assertEqual(m.parse_from_block(page), [
            {"type": "vendor", "vendor": "Thanthaldis Snowgleam", "zone": "Alterac Mountains"},
            {"type": "reputation", "faction": "Everlook"},
            {"type": "world", "zone": "Uldaman"},
        ])

    def test_a_page_without_the_block_has_no_sources(self):
        self.assertEqual(m.parse_from_block("<html></html>"), [])
