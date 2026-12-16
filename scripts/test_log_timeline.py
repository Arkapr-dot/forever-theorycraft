import json
import os
import subprocess
import sys
import tempfile
import unittest

HERE = os.path.dirname(os.path.abspath(__file__))
BOSS = "Creature-0-1-1-1-900-0000000001"
ADD = "Creature-0-1-1-1-901-00000000{:02d}"
ME = "Player-1-00000001"


def adv(guid, hp, max_hp, armor, level):
    return f"{guid},0000000000000000,{hp},{max_hp},0,0,{armor},0,0,0,1,0,0,0,0.0,0.0,0,0.0,{level}"


def swing(t, dst, name, hp, max_hp, armor, level, amount):
    return (
        f'12/16/2026 20:00:{t:07.4f}  SWING_DAMAGE_LANDED,{ME},"Secret Name",0x514,0x0,'
        f'{dst},"{name}",0x10a48,0x0,{adv(dst, hp, max_hp, armor, level)},{amount},{amount},-1,1,0,0,0,nil,nil,nil'
    )


LOG = [
    "12/16/2026 19:59:59.0000  COMBAT_LOG_VERSION,22,ADVANCED_LOG_ENABLED,1,BUILD_VERSION,1.60.1,PROJECT_ID,18",
    swing(0.5, BOSS, "Big Boss", 1000, 1000, 3000, 63, 999),  # before the pull: ignored
    '12/16/2026 20:00:01.0000  ENCOUNTER_START,1,"Big Boss",242,20,1',
    swing(1.0, BOSS, "Big Boss", 1000, 1000, 3731, 63, 100),
    swing(2.0, BOSS, "Big Boss", 900, 1000, 3226, 63, 100),
    swing(10.0, ADD.format(1), "Add", 50, 50, 3000, 60, 50),
    swing(10.5, ADD.format(2), "Add", 50, 50, 3000, 60, 50),
    f'12/16/2026 20:00:11.0000  UNIT_DIED,0000000000000000,nil,0x80000000,0x80000000,{ADD.format(1)},"Add",0x10a48,0x0,0',
    swing(30.0, ADD.format(3), "Add", 50, 50, 3000, 60, 50),
    '12/16/2026 20:00:41.0000  ENCOUNTER_END,1,"Big Boss",242,20,1,40000',
    swing(45.0, BOSS, "Big Boss", 0, 1000, 3000, 63, 999),  # after the kill: ignored
]


class LogTimeline(unittest.TestCase):
    def test_describes_one_pull_without_names(self):
        with tempfile.TemporaryDirectory() as d:
            log, out = os.path.join(d, "log.txt"), os.path.join(d, "out.json")
            with open(log, "w", newline="") as f:
                f.write("\r\n".join(LOG) + "\r\n")
            subprocess.run([sys.executable, "-I", os.path.join(HERE, "log_timeline.py"), log, out], check=True, capture_output=True)
            with open(out) as f:
                text = f.read()
        self.assertNotIn("Secret Name", text)
        [pull] = json.loads(text)
        self.assertEqual((pull["encounter"], pull["kill"], pull["duration"]), ("Big Boss", True, 40.0))
        boss, add = pull["units"]
        self.assertEqual((boss["name"], boss["max_hp"], boss["armor"], boss["level"]), ("Big Boss", 1000, [3731], [63]))
        self.assertEqual(pull["main"]["armor_steps"], [[0.0, 3731], [1.0, 3226]])
        self.assertEqual((add["npc"], add["units"]), (901, 3))
        self.assertEqual(add["waves"], [[9.0, 2], [29.0, 1]])
        self.assertEqual(boss["damage_share"], round(200 / 350, 3))


if __name__ == "__main__":
    unittest.main()
