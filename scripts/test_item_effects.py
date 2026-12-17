"""Tests for item_effects.py. Run: python3 -I -m unittest discover -s scripts -p 'test_item_effects.py'.
Each text is a real item tooltip line."""
import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from item_effects import classify  # noqa: E402


class ClassifyTests(unittest.TestCase):
    def check(self, text, expected):
        self.assertEqual(classify(text), expected, text)

    def test_damage_proc(self):
        self.check(
            "Chance on hit: Blasts a target for 160 to 250 Frost damage.",
            {"kind": "damage_proc", "min_damage": 160, "max_damage": 250, "school": "frost"},
        )
        self.check(
            "Equip: Melee attacks with this weapon deal 22 to 33 Frost damage.",
            {"kind": "damage_proc", "chance_percent": 100, "min_damage": 22, "max_damage": 33, "school": "frost"},
        )

    def test_effects_on_the_wearer_are_utility(self):
        for text in [
            "Chance on hit: Heals wielder of 42 damage.",
            "Chance on hit: Shields the wielder from physical damage, absorbing 82 to 128 damage. Lasts 20 sec.",
            "Equip: Sometimes heals bearer of 158 to 238 damage when damaging an enemy in melee. This effect occurs twice as often.",
            "Chance on hit: Reduces target enemy's attack power by 24 for 30 sec.",
            "Use: Removes 1 Bleed effect. While in or on Water, removes all Bleed, Disease, and Poison effects. (5 Min Cooldown)",
        ]:
            self.check(text, {"kind": "utility"})
        # A drain hurts the target: not utility.
        self.assertEqual(
            classify("Chance on hit: Drains target for 21 Shadow damage every 1 sec and transfers it to the caster. Lasts for 10 sec.")["kind"],
            "unknown",
        )

    def test_dot_proc_bleed_is_physical(self):
        self.check(
            "Chance on hit: Wounds the target causing them to bleed for 155 damage over 15 sec.",
            {"kind": "dot_proc", "dot_damage": 155, "dot_seconds": 15, "school": "physical"},
        )

    def test_dot_every_tick(self):
        # 42 every 3 sec for 12 sec is 168 in total.
        self.check(
            "Chance on hit: Diseases target enemy for 42 Nature damage every 3 sec for 12 sec.",
            {"kind": "dot_proc", "dot_damage": 168, "dot_seconds": 12, "school": "nature"},
        )

    def test_extra_attacks(self):
        self.check(
            "Equip: 1% chance on Melee hit to gain 1 extra attack. Attacks against Dwarves are 3 times as likely to activate this effect.",
            {"kind": "extra_attack", "chance_percent": 1, "extra_attacks": 1},
        )
        self.check(
            "Equip: Attacks have a chance to grant 2 extra attacks on your next swing. Attacks against Orcs are 2 times as likely to activate this effect.",
            {"kind": "extra_attack", "extra_attacks": 2},
        )

    def test_stat_procs(self):
        self.check(
            "Chance on hit: Knocks target silly for 2 sec and increases Strength by 53 for 20 sec.",
            {"kind": "stat_proc", "strength": 53, "duration": 20},
        )
        self.check(
            "Chance on hit: Increases Attack Power by 102 and melee attack speed by 6% for 15 sec.",
            {"kind": "stat_proc", "attack_power": 102, "haste_percent": 6, "duration": 15},
        )
        self.check("Chance on melee attack to restore 20 Energy.", {"kind": "stat_proc", "energy": 20})

    def test_on_use(self):
        self.check(
            "Use: Increases your melee and ranged attack power by 280. Effect lasts for 20 sec. (2 Min Cooldown)",
            {"kind": "on_use", "attack_power": 280, "duration": 20, "cooldown": 120},
        )
        # Diamond Flask: the Strength follows the heal and lasts its own minute.
        self.check(
            "Use: Restores 1120 Health over 5 sec. This healing is strongest at first. If finished, gain 20 Strength for 1 min. (6 Min Cooldown)",
            {"kind": "on_use", "strength": 20, "duration": 60, "cooldown": 360},
        )
        # Flamebreak Talisman and Blackhand's Breadth: the bonus near an elemental or on Orcs is left out.
        self.check(
            "Use: Increase your agility by 33 for 30 sec. If there is an elemental nearby, gain an additional 33. (5 Min Cooldown)",
            {"kind": "on_use", "agility": 33, "duration": 30, "cooldown": 300},
        )
        self.check(
            "Use: Marks your target, increasing your Critical Strike chance against them by 5% for 20 sec. This effect is doubled against Orcs and Ogres. (5 Min Cooldown)",
            {"kind": "on_use", "crit_percent": 5, "duration": 20, "cooldown": 300},
        )

    def test_creature_attack_power(self):
        self.check(
            "Equip: +15 Attack Power against Mechanical units.",
            {"kind": "creature_attack_power", "attack_power": 15, "creature": "mechanical"},
        )
        self.check(
            "Increases Attack Power against Beasts by 36.",
            {"kind": "creature_attack_power", "attack_power": 36, "creature": "beast"},
        )

    def test_no_damage_effects(self):
        self.check("Equip: Increases damage done by Fire spells and effects by up to 20.", {"kind": "spell"})
        self.check("Has a 5% chance per hit of giving you 25 points of damage absorption. Cannot occur more often than once every 5 sec.", {"kind": "utility"})
        self.check("Equip: Reduces the hit chance of Fear effects against you by 5%.", {"kind": "utility"})

    def test_unknown_stays_a_warning(self):
        # Either damage or a Strength buff: neither kind fits.
        self.assertEqual(
            classify("Equip: Your attacks have a chance to Wax, dealing 189 Arcane damage or Wane, granting 40 Strength for 10 sec.")["kind"],
            "unknown",
        )


if __name__ == "__main__":
    unittest.main()
