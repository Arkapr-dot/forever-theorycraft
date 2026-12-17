-- Integrity checks run after the tables are loaded (`cargo run -p forever-data -- build`).
-- Each check is a query that returns the rows breaking a rule, one text column per row;
-- a check passes when it returns none. Foreign keys are checked separately.

-- check: a sourced or verified value names a known source
SELECT 'class_value ' || class || '.' || key FROM class_value WHERE status IN ('sourced', 'verified') AND source IS NOT NULL AND source_id IS NULL
UNION ALL SELECT 'ability ' || class || '.' || id FROM ability WHERE status IN ('sourced', 'verified') AND source IS NOT NULL AND source_id IS NULL
UNION ALL SELECT 'talent effects ' || class || '.' || id FROM talent WHERE effects_status IN ('sourced', 'verified') AND effects_source IS NOT NULL AND effects_source_id IS NULL
UNION ALL SELECT 'race ' || id FROM race WHERE status IN ('sourced', 'verified') AND source IS NOT NULL AND source_id IS NULL
UNION ALL SELECT 'class_race ' || class || '.' || race FROM class_race WHERE status IN ('sourced', 'verified') AND source IS NOT NULL AND source_id IS NULL
UNION ALL SELECT 'proc ' || name FROM proc WHERE status IN ('sourced', 'verified') AND source_id IS NULL
UNION ALL SELECT 'item_use ' || item_id FROM item_use WHERE status IN ('sourced', 'verified') AND source_id IS NULL
UNION ALL SELECT 'buff ' || id FROM buff WHERE status IN ('sourced', 'verified') AND source_id IS NULL
UNION ALL SELECT 'buff_ramp ' || buff FROM buff_ramp WHERE status IN ('sourced', 'verified') AND source_id IS NULL
UNION ALL SELECT 'boss_value ' || boss_id || '.' || key FROM boss_value WHERE status IN ('sourced', 'verified') AND source IS NOT NULL AND source_id IS NULL
UNION ALL SELECT 'boss_target ' || boss_id || '.' || name FROM boss_target WHERE status IN ('sourced', 'verified') AND source IS NOT NULL AND source_id IS NULL;

-- check: an item of a set is one of the set's pieces
SELECT 'item ' || i.id || ' set ' || i.set_id FROM item i
WHERE i.set_id IS NOT NULL AND NOT EXISTS (SELECT 1 FROM set_item s WHERE s.set_id = i.set_id AND s.item_id = i.id);

-- check: a set bonus needs no more pieces than the set has
SELECT 'set ' || b.set_id || ' bonus ' || b.pieces FROM set_bonus b
WHERE b.pieces > (SELECT count(*) FROM set_item s WHERE s.set_id = b.set_id);

-- check: a set bonus gives stats, an effect or a proc
SELECT 'set ' || b.set_id || ' bonus ' || b.position FROM set_bonus b
WHERE b.proc IS NULL
  AND NOT EXISTS (SELECT 1 FROM set_bonus_stat s WHERE s.set_id = b.set_id AND s.bonus = b.position)
  AND NOT EXISTS (SELECT 1 FROM set_bonus_effect e WHERE e.set_id = b.set_id AND e.bonus = b.position);

-- check: set bonuses are listed by piece count
SELECT 'set ' || b.set_id || ' bonus ' || b.position FROM set_bonus b
JOIN set_bonus p ON p.set_id = b.set_id AND p.position = b.position - 1 WHERE b.pieces < p.pieces;

-- check: ability ranks are in order of level
SELECT r.class || '.' || r.ability || ' rank ' || r.position FROM ability_rank r
JOIN ability_rank p ON p.class = r.class AND p.ability = r.ability AND p.position = r.position - 1
WHERE r.level < p.level OR r.rank <= p.rank;

-- check: a talent has one text per rank
SELECT t.class || '.' || t.id FROM talent t
WHERE (SELECT count(*) FROM talent_rank_text r WHERE r.class = t.class AND r.talent = t.id AND r.rank <= t.max_rank) <> t.max_rank
   OR EXISTS (SELECT 1 FROM talent_rank_text r WHERE r.class = t.class AND r.talent = t.id AND r.rank > t.max_rank);

-- check: a talent requires one in the same tree, above it or right beside it
SELECT t.class || '.' || t.id FROM talent t JOIN talent r ON r.class = t.class AND r.id = t.requires
WHERE r.tree <> t.tree OR r.tier > t.tier OR (r.tier = t.tier AND abs(r.col - t.col) <> 1);

-- check: two talents of a tree do not share a cell
SELECT a.class || '.' || a.id || ' and ' || b.id FROM talent a JOIN talent b
  ON a.class = b.class AND a.tree = b.tree AND a.tier = b.tier AND a.col = b.col AND a.id < b.id;

-- check: a simulated race and class pair has base stats for every level
SELECT c.class || '.' || c.race FROM class_race c
WHERE c.position_in_class IS NOT NULL
  AND (SELECT count(*) FROM base_stats b WHERE b.class = c.class AND b.race = c.race) <> 60;

-- check: a talent's simulated effects carry a status, and a talent with effects has one
SELECT e.class || '.' || e.talent FROM talent_effect e JOIN talent t ON t.class = e.class AND t.id = e.talent
WHERE t.effects_status IS NULL;

-- check: every mechanic kind says what each family can do
SELECT k.id || ' ' || f.family FROM mechanic_kind k CROSS JOIN (SELECT DISTINCT family FROM mechanic_access) f
WHERE NOT EXISTS (SELECT 1 FROM mechanic_access a WHERE a.kind = k.id AND a.family = f.family);

-- check: a buff's talent is a talent of some class
SELECT 'buff ' || b.id FROM buff b WHERE b.talent IS NOT NULL AND NOT EXISTS (SELECT 1 FROM talent t WHERE t.id = b.talent);

-- check: a mechanics or adds value has its windows
SELECT v.boss_id || '.' || v.key FROM boss_value v
WHERE (v.key = 'mechanics' AND NOT EXISTS (SELECT 1 FROM boss_window w WHERE w.boss_id = v.boss_id))
   OR (v.key = 'adds' AND NOT EXISTS (SELECT 1 FROM boss_add a WHERE a.boss_id = v.boss_id));

-- check: every proc is used by an item, a set bonus, an enchant or a buff
SELECT p.name FROM proc p
WHERE NOT EXISTS (SELECT 1 FROM item WHERE proc = p.name) AND NOT EXISTS (SELECT 1 FROM set_bonus WHERE proc = p.name)
  AND NOT EXISTS (SELECT 1 FROM enchant WHERE proc = p.name) AND NOT EXISTS (SELECT 1 FROM buff WHERE proc = p.name);

-- check: an adds window's target is one of its boss's targets, and only buff windows give haste or regeneration
SELECT w.boss_id || '.' || w.position FROM boss_window w
WHERE (w.target IS NOT NULL AND (w.kind <> 'adds'
       OR NOT EXISTS (SELECT 1 FROM boss_target t WHERE t.boss_id = w.boss_id AND t.position = w.target AND t.level IS NOT NULL AND t.armor IS NOT NULL)))
   OR ((w.haste_percent IS NOT NULL OR w.mana_regen_percent IS NOT NULL) AND w.kind <> 'buff');
