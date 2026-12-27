// ==== LOGIC (ruleset-logic 1): the Ruleset editor replaces this section ====
// The generic interpreter: it reads the RULESET map above over the Team and Player values the
// host registers (the script API is listed in the aatf crate's doc) and reports each
// violation as a map the host converts. The rules it applies are described in the spec
// (spec/aatf_rules.md "How a player is read", "The card economy", "The interpreter").
//
// Rhai copies every argument of a call except a method call's receiver (`this`), so the
// functions that read the ruleset are written as methods on it (`rules.read_player(...)`),
// and the condition evaluator as a method on the team: those are the two large values.

// ---- What the schema leaves to the interpreter

// The seven COM playing styles: the reserved `com` card group.
fn com_styles() {
    ["trickster", "mazing_run", "speeding_bullet", "incisive_run", "long_ball_expert",
     "early_cross", "long_ranger"]
}

// The thirteen positions, in the position table's order.
fn positions() {
    ["GK", "CB", "LB", "RB", "DMF", "CMF", "LMF", "RMF", "AMF", "LWF", "RWF", "SS", "CF"]
}

// The ability stats every tier targets; a version lacking one answers `()` and is skipped.
fn ability_stats() {
    ["attacking_prowess", "ball_control", "dribbling", "low_pass", "lofted_pass", "finishing",
     "place_kicking", "swerve", "heading", "defensive_prowess", "ball_winning", "kicking_power",
     "speed", "explosive_power", "body_control", "physical_contact", "jump", "goalkeeping",
     "catching", "clearing", "reflexes", "coverage", "stamina", "tight_possession", "aggression"]
}

// How far, in centimetres, a height system may be from the total height of a team no quota
// system takes and still be a system that team is read under. Not a ruleset field: it only
// chooses which errors an already failing team is shown, never whether a team passes, and only
// a ruleset with several quota systems reaches it. 15 is about three players a bracket off.
fn nearest_reach_cm() { 15 }

// ---- Reading a map whose field the file may leave out (its empty value then)

fn num(map, key) { if key in map && map[key] != () { map[key] } else { 0 } }
fn list(map, key) { if key in map && map[key] != () { map[key] } else { [] } }
fn table(map, key) { if key in map && map[key] != () { map[key] } else { #{} } }
fn flag(map, key) { if key in map && map[key] != () { map[key] } else { false } }

// A `PerTier` value for `tier_id`: the number itself, or the map's entry (`()` when the tier
// is absent from it, which leaves that tier unaffected).
fn per_tier(value, tier_id) {
    if type_of(value) == "map" {
        if tier_id in value { value[tier_id] } else { () }
    } else {
        value
    }
}

// The ruleset with every list or map the file may leave out present and empty, so the hot
// paths read `this.specials` or `this.heights.brackets` directly: a `list(this, ...)` call
// would copy the whole ruleset each time.
fn normalized(rules) {
    rules.tiers = list(rules, "tiers");
    rules.specials = list(rules, "specials");
    rules.team_settings = list(rules, "team_settings");
    rules.suggestions = list(rules, "suggestions");
    rules.card_groups = table(rules, "card_groups");
    rules.medal_systems = list(rules, "medal_systems");
    let heights = table(rules, "heights");
    heights.brackets = list(heights, "brackets");
    heights.systems = list(heights, "systems");
    rules.heights = heights;
    let stats = table(rules, "stats");
    stats.rating = list(stats, "rating");
    stats.at_most = list(stats, "at_most");
    rules.stats = stats;
    // A special whose `when` names no tier and no bracket is `tier_free`: its
    // answer is the same under every tier and bracket, so `read_player` asks it
    // once per player where `profile` used to ask per tier per walk, each ask a
    // call copying `system`, `player` and the `when`.
    let specials = [];
    for special in rules.specials {
        special.tier_free_when = !names_tier_or_bracket(special.when);
        specials.push(special);
    }
    rules.specials = specials;
    rules
}

// ---- The five functions the host calls

// The team's violations, with the medal system its counts matched (its label, `()` when none
// did or the ruleset has none) and the height system it was read under (its id, or `()`).
fn check_team(team) {
    let rules = normalized(global::RULESET);
    let reading = rules.team_reading(team);
    let checks = reading.checks;
    if checks == () {
        let read = reading.read;
        if read == () { read = rules.read_team(team, reading.system); }
        checks = rules.checks_under(team, reading.system, read, reading.failed);
    }
    let found = checks.found;
    if is_def_fn("custom_checks", 1) {
        found += custom_checks(team);
    }
    #{
        violations: found,
        medal_system: checks.medal_system,
        height_system: if reading.system == () { () } else { reading.system.id },
    }
}

// Every check that depends on the height system, with every player of `team` read under
// `system` (`read`): each player's, then the team's, as `#{ found, medal_system }`;
// `failed` is `height_reading`'s. `this` is the ruleset.
fn checks_under(team, system, read, failed) {
    let found = [];
    // Every player is read before any is checked: a height hint names the brackets with
    // room, which the whole team's reading decides.
    let room = this.height_room(system, read);
    for r in read {
        if r.tier == () {
            found.push(#{
                kind: "NoTier", slot: r.player.slot, heights: this.tier_heights(r.player.height),
            });
            continue;
        }
        found += this.player_checks(team, system, r.player, r.tier, r.profile, room);
    }
    let team_found = this.team_checks(team, system, read, failed);
    found += team_found.found;
    #{ found: found, medal_system: team_found.medal_system }
}

// The id of the height system `check_team` reads `team` under, `()` when none holds. Working
// it out reads the whole team, so the host asks once per team and passes the answer to the
// three functions below as `system`.
fn team_height_system(team) {
    let rules = normalized(global::RULESET);
    let system = rules.height_system(team);
    if system == () { () } else { system.id }
}

// The targets `player` must carry as tier `tier` (its id) on `team` read under height system
// `system` (`team_height_system`'s answer): every ability stat's, form, injury resistance and
// the weak-foot limits, the specials applied as `check_team` applies them.
fn tier_values(player, tier, team, system) {
    let rules = normalized(global::RULESET);
    let t = rules.tier(tier);
    if t == () { throw "unknown tier " + tier; }
    let system = rules.system_named(system);
    let p = rules.profile(team, system, player, tier, rules.tier_free_whens(team, system, player));
    let weak_foot = weak_foot_of(t, p);
    #{
        stats: targets(t, p),
        form: raised_target(t, p, "form"),
        injury_resistance: raised_target(t, p, "injury_resistance"),
        weak_foot: #{ usage: num(weak_foot, "usage"), accuracy: num(weak_foot, "accuracy") },
    }
}

// The card economy of `player` as tier `tier` on `team` read under height system `system`
// (`team_height_system`'s answer): the card limit (his extra A positions deducted, an untaken
// choice's `cards` counted), the free count per group, the free and required cards, the A
// positions allowed.
fn card_limits(player, tier, team, system) {
    let rules = normalized(global::RULESET);
    let t = rules.tier(tier);
    if t == () { throw "unknown tier " + tier; }
    let system = rules.system_named(system);
    let p = rules.profile(team, system, player, tier, rules.tier_free_whens(team, system, player));
    let cards = rules.card_summary(t, p, player);
    // The check resolves a choice only when an option is needed, so `p`
    // carries no effect of an untaken choice; the reported limit counts
    // the room an untaken one still gives: each's first `cards` option
    // applied to `open`, whose summary's limit stands.
    let open = p;
    let limit = cards.limit;
    for choice in p.choices {
        if choice.label in p.taken { continue; }
        for option in choice.options {
            if "cards" in option {
                open = apply_effects(open, tier, choice.label, choice.severity, option, choice.from);
                limit = rules.card_summary(t, open, player).limit;
                break;
            }
        }
    }
    let free_cards = [];
    for card in p.free_cards { if !(card in free_cards) { free_cards.push(card); } }
    let required_cards = [];
    for required in p.require_cards { required_cards.push(required.card); }
    #{
        non_free: cards.non_free,
        limit: limit, free: cards.free, free_cards: free_cards,
        required_cards: required_cards, a_positions: cards.a_allowance,
        max_a_positions: p.max_a_positions,
    }
}

// The tier `player` is read as by `check_team` on `team` read under height system `system`
// (`team_height_system`'s answer): recognition (`read_player`) under that system; its id, or
// `()` when no tier's `when` holds (`check_team`'s `NoTier`).
fn player_tier(player, team, system) {
    let rules = normalized(global::RULESET);
    let r = rules.read_player(team, rules.system_named(system), player);
    if r.tier == () { () } else { r.tier.id }
}

// ---- Conditions

// Whether `cond` holds for `player` read as tier `tier_id` in bracket `bracket_id` (each `()`
// when not known yet); `this` is the team. An absent or empty condition holds. A present
// list field is a list (the host's schema refused anything else), tested by key first: this
// runs for every special of every tier of every player.
fn condition_holds(system, player, tier_id, bracket_id, cond) {
    if cond == () { return true; }
    if "tiers" in cond && cond.tiers.len() > 0 && !(tier_id in cond.tiers) { return false; }
    if "positions" in cond && cond.positions.len() > 0 && !(player.position in cond.positions) {
        return false;
    }
    if "systems" in cond && cond.systems.len() > 0
        && (system == () || !(system.id in cond.systems)) {
        return false;
    }
    if "brackets" in cond && cond.brackets.len() > 0 && !(bracket_id in cond.brackets) {
        return false;
    }
    if "height_min" in cond && player.height < cond.height_min { return false; }
    if "height_max" in cond && player.height > cond.height_max { return false; }
    if "captain" in cond && (this.captain == player.slot) != cond.captain { return false; }
    if "playing_styles" in cond && cond.playing_styles.len() > 0
        && !(player.playing_style in cond.playing_styles) {
        return false;
    }
    if "holds" in cond && cond.holds.len() > 0 {
        let held = player.cards;
        let any = false;
        for card in cond.holds { if card in held { any = true; break; } }
        if !any { return false; }
    }
    if "rated_a_at" in cond && cond.rated_a_at.len() > 0 && !player.rated_at(cond.rated_a_at, "A") {
        return false;
    }
    if "rated_b_at" in cond && cond.rated_b_at.len() > 0 && !player.rated_at(cond.rated_b_at, "B") {
        return false;
    }
    if "name_colors" in cond && cond.name_colors.len() > 0
        && !(player.name_color in cond.name_colors) {
        return false;
    }
    if "fielded_only_at" in cond && !this.fielded_only_at(player, cond.fielded_only_at) {
        return false;
    }
    if "ranges" in cond {
        for key in cond.ranges.keys() {
            let value = player_value(player, key);
            if value == () || value < cond.ranges[key][0] || value > cond.ranges[key][1] {
                return false;
            }
        }
    }
    if "strong_foot" in cond && player.strong_foot != cond.strong_foot { return false; }
    if "any" in cond && cond.any.len() > 0 {
        let holds = false;
        for entry in cond.any {
            if this.condition_holds(system, player, tier_id, bracket_id, entry) {
                holds = true;
                break;
            }
        }
        if !holds { return false; }
    }
    if "not" in cond && this.condition_holds(system, player, tier_id, bracket_id, cond["not"]) {
        return false;
    }
    true
}

// Whether `cond` names the tier or the bracket anywhere `condition_holds` would
// read them: a `tiers` or `brackets` key of its own, or one in a nested `any` or
// `not` entry (the only keys it recurses into). `()` names neither.
fn names_tier_or_bracket(cond) {
    if cond == () { return false; }
    if "tiers" in cond || "brackets" in cond { return true; }
    if "any" in cond {
        for entry in cond.any {
            if names_tier_or_bracket(entry) { return true; }
        }
    }
    if "not" in cond && names_tier_or_bracket(cond["not"]) { return true; }
    false
}

// `player`'s `PlayerValue` `key`: an ability stat through `player.stat` (`()`
// where the version lacks it, failing the range), the accessor of the same
// name for the six other names.
fn player_value(player, key) {
    if key == "age" { player.age }
    else if key == "weight" { player.weight }
    else if key == "form" { player.form }
    else if key == "injury_resistance" { player.injury_resistance }
    else if key == "weak_foot_usage" { player.weak_foot_usage }
    else if key == "weak_foot_accuracy" { player.weak_foot_accuracy }
    else { player.stat(key) }
}

// Whether `this` (a player) is rated `rating` at any of `positions`.
fn rated_at(positions, rating) {
    for pos in positions { if this.rating_at(pos) == rating { return true; } }
    false
}

// The height system `team` is read under (`team_reading`), `()` when no system holds:
// `team_height_system`'s answer, which the host passes back to the tier helpers, so a quick
// action and the check agree. `this` is the ruleset.
fn height_system(team) {
    this.team_reading(team).system
}

// The height system whose id is `id`, `()` for `()`: the `system` the host passes back from
// `team_height_system`. An id no system has is thrown. `this` is the ruleset.
fn system_named(id) {
    if id == () { return (); }
    for system in this.heights.systems { if system.id == id { return system; } }
    throw "unknown height system " + id;
}

// The first height system that holds as `system`: its `any_player` holds for some player
// (empty: always) and, for a `by_quotas` one, its quota and pool checks find nothing with
// every player read under it — reading the team under each candidate is what lets an
// allowance or a tier a special gives under one system count toward that system's quotas;
// `()` when no system holds. As `failed`, each `by_quotas` system tried before it (its
// `any_player` held, its checks found something) as `#{ system, findings, read }`,
// `findings` being `height_findings` with the team read under that system (`read`), in the
// file's order. As `read`, the team read under `system` when that reading was done here,
// else `()`. `this` is the ruleset.
fn height_reading(team) {
    let failed = [];
    for system in this.heights.systems {
        if !any_player_holds(team, system) { continue; }
        if !flag(system, "by_quotas") { return #{ system: system, failed: failed, read: () }; }
        let read = this.read_team(team, system);
        let findings = this.height_findings(system, read);
        if findings.len() == 0 { return #{ system: system, failed: failed, read: read }; }
        failed.push(#{ system: system, findings: findings, read: read });
    }
    #{ system: (), failed: failed, read: () }
}

// `height_reading`'s map with the system the team is read under as `system`, and as
// `checks` the `checks_under` answer when choosing it ran them (else `()`). A team that
// `height_reading` leaves to the last system after a quota system failed is read under the
// candidate whose checks report the fewest errors: each system within `nearest_reach_cm`
// of the team's total height (`height_distance`), among the quota systems tried and the
// last system; ties go to the nearer, then to the file's order; with no candidate, the last
// system. Reading it under the last system alone would show a Manlet team one player off
// its brackets as its Manlets' raised stats, where the organizer looks for the one
// team-wide height issue; reading it under the fewest errors alone would pick, for a team
// far from every quota system, whichever system its errors favour. `this` is the ruleset.
fn team_reading(team) {
    let reading = this.height_reading(team);
    reading.checks = ();
    if reading.failed.len() == 0 || !this.is_last_system(reading.system) { return reading; }
    reading.read = this.read_team(team, reading.system);
    let candidates = reading.failed;
    candidates.push(#{ system: reading.system, read: reading.read });
    let best = ();
    for candidate in candidates {
        let distance = this.height_distance(candidate.system, candidate.read);
        if distance > nearest_reach_cm() { continue; }
        let checks = this.checks_under(team, candidate.system, candidate.read, reading.failed);
        let errors = 0;
        for v in checks.found { if severity_of(v) == "error" { errors += 1; } }
        if best == () || errors < best.errors
            || (errors == best.errors && distance < best.distance) {
            best = #{
                system: candidate.system, read: candidate.read, checks: checks, errors: errors,
                distance: distance,
            };
        }
    }
    if best != () {
        reading.system = best.system;
        reading.read = best.read;
        reading.checks = best.checks;
    }
    reading
}

// Whether `system` is the ruleset's last height system, the one that takes every team the
// systems before it leave. `this` is the ruleset.
fn is_last_system(system) {
    let systems = this.heights.systems;
    system != () && systems.len() > 0 && systems[systems.len() - 1].id == system.id
}

// How many centimetres the team, read under `system` as `read`, stands from it: its total
// height (each player's height less his allowance) against the system's baseline (each
// quota times its bracket's height, summed), or, for a system with `extra_height`, against
// the span from the baseline to the baseline plus the pool; 0 inside it. `this` is the
// ruleset.
fn height_distance(system, read) {
    let total = 0;
    for r in read {
        total += r.player.height - (if r.profile == () { 0 } else { r.profile.allowance });
    }
    let quotas = table(system, "quotas");
    let low = 0;
    for bracket in this.heights.brackets {
        if bracket.id in quotas { low += quotas[bracket.id] * bracket_height(bracket); }
    }
    let high = low;
    if "extra_height" in system && system.extra_height != () {
        high += system.extra_height.total;
    }
    if total < low { low - total } else if total > high { total - high } else { 0 }
}

// The height a bracket stands for in a system's baseline: an `exactly` bracket's lowest
// height, an `up_to` bracket's top.
fn bracket_height(bracket) {
    if "up_to" in bracket { return bracket.up_to; }
    let lowest = bracket.exactly[0];
    for h in bracket.exactly { lowest = min(lowest, h); }
    lowest
}

// Whether `system`'s `any_player` holds for some player of `team` (empty: always).
fn any_player_holds(team, system) {
    let cond = table(system, "any_player");
    if cond.keys().len() == 0 { return true; }
    for player in team.players {
        if team.condition_holds((), player, (), (), cond) { return true; }
    }
    false
}

// Every player of `team` read under `system` (`read_player`); `this` is the ruleset.
fn read_team(team, system) {
    let read = [];
    for player in team.players { read.push(this.read_player(team, system, player)); }
    read
}

// ---- Reading a player as a tier: the specials' effects, the bracket, the choices

// The first bracket taking `height` (an `up_to` bracket takes heights above the brackets
// before it), or `()`; `this` is the ruleset.
fn bracket_of(height) {
    let floor = 0;
    for bracket in this.heights.brackets {
        if "up_to" in bracket {
            if height > floor && height <= bracket.up_to { return bracket.id; }
            floor = max(floor, bracket.up_to);
        } else {
            if height in bracket.exactly { return bracket.id; }
            for h in bracket.exactly { floor = max(floor, h); }
        }
    }
    ()
}

// Each `tier_free` special's `when` answer for `player` under `system`, index-aligned
// with `specials`: a marked `when` reads neither `tier_id` nor `bracket_id`, so this
// one answer is what `profile`'s two walks get for every tier; `this` is the ruleset.
fn tier_free_whens(team, system, player) {
    let answers = [];
    for special in this.specials {
        answers.push(special.tier_free_when
            && team.condition_holds(system, player, (), (), special.when));
    }
    answers
}

// How `player` reads as `tier_id`: height allowances first, then the bracket, then every
// other effect of the specials whose condition holds, then the choices; `this` is the ruleset.
// `tier_free_whens` is that function's list, so a `tier_free` `when` reads its stored
// answer and only the rest ask `condition_holds` (the `height_allowance` gate still
// skips the ask first).
fn profile(team, system, player, tier_id, tier_free_whens) {
    let p = #{
        allowance: 0, bracket: (), bonus: #{}, targets: #{}, cards: 0, free: #{},
        free_cards: [], require_cards: [], a_positions: 0, max_a_positions: (), weak_foot: (),
        form: 0, injury_resistance: 0, forbids: [], choices: [], taken: [], recognized_at: 0,
        stat_warning: (),
    };
    for (special, i) in this.specials {
        let then = table(special, "then");
        if !("height_allowance" in then) { continue; }
        let holds = if special.tier_free_when {
            tier_free_whens[i]
        } else {
            team.condition_holds(system, player, tier_id, (), special.when)
        };
        if holds {
            p.allowance += then.height_allowance;
        }
    }
    p.bracket = this.bracket_of(player.height - p.allowance);
    for (special, i) in this.specials {
        let holds = if special.tier_free_when {
            tier_free_whens[i]
        } else {
            team.condition_holds(system, player, tier_id, p.bracket, special.when)
        };
        if holds {
            p = apply_effects(p, tier_id, special.label, severity_of(special), table(special, "then"), i);
        }
    }
    // Recognition reads the tier before its choices: an option only raises a target, so a
    // player who rates the tier without it is that tier (a silver taking part of an
    // optional bonus is no regular).
    p.recognized_at = this.expected_rating(this.tier(tier_id), p);
    this.resolve_choices(tier_id, p, player)
}

// A special's severity, `error` when it names none.
fn severity_of(special) {
    if "severity" in special && special.severity != () { special.severity } else { "error" }
}

// `p` with `then`'s effects applied for `tier_id`: numeric effects add up, replacing effects
// take the last value, a `height_allowance` is left to `profile`, and a `choice` waits for
// `resolve_choices`. `from` is the effect's owner in `specials`: a replacing effect applies
// only when no special after it set the same one (a choice resolves after every special, so
// its option gives way to a later special's replacement).
fn apply_effects(p, tier_id, label, severity, then, from) {
    let bonus = table(then, "stat_bonus");
    for key in bonus.keys() {
        let amount = per_tier(bonus[key], tier_id);
        if amount != () { p.bonus[key] = num(p.bonus, key) + amount; }
    }
    let targets = table(then, "stat_target");
    for key in targets.keys() {
        let value = per_tier(targets[key], tier_id);
        if value != () { p.targets[key] = value; }
    }
    if "cards" in then {
        let value = per_tier(then.cards, tier_id);
        if value != () { p.cards += value; }
    }
    let free = table(then, "free");
    for key in free.keys() {
        let value = per_tier(free[key], tier_id);
        if value != () { p.free[key] = num(p.free, key) + value; }
    }
    p.free_cards += list(then, "free_cards");
    for card in list(then, "require_cards") {
        p.require_cards.push(#{ card: card, severity: severity });
    }
    if "a_positions" in then {
        let value = per_tier(then.a_positions, tier_id);
        if value != () { p.a_positions += value; }
    }
    if "max_a_positions" in then && num(p, "max_a_positions_from") <= from {
        p.max_a_positions = then.max_a_positions;
        p.max_a_positions_from = from;
    }
    if "form" in then {
        let value = per_tier(then.form, tier_id);
        if value != () { p.form += value; }
    }
    if "injury_resistance" in then {
        let value = per_tier(then.injury_resistance, tier_id);
        if value != () { p.injury_resistance += value; }
    }
    if "weak_foot" in then && num(p, "weak_foot_from") <= from {
        p.weak_foot = then.weak_foot;
        p.weak_foot_from = from;
    }
    if "forbid" in then {
        p.forbids.push(#{ label: label, text: then.forbid, severity: severity });
    }
    // Replaces the tier's `stat_warning`, the last in `specials` order; no `from`
    // gate, since a `choice` option may not hold one (the load rules refuse it).
    if "stat_warning" in then {
        let value = per_tier(then.stat_warning, tier_id);
        if value != () { p.stat_warning = value; }
    }
    if "choice" in then {
        p.choices.push(#{ label: label, severity: severity, options: then.choice, from: from });
    }
    p
}

// `p` with each choice's first used option applied, the used choices' labels in `taken`;
// `this` is the ruleset. An option is used when, without it, the player exceeds a limit
// the option, applied, raises for him.
fn resolve_choices(tier_id, p, player) {
    let tier = this.tier(tier_id);
    for choice in p.choices {
        // `p` stays put through a choice's options (the first used option applies
        // and ends the loop), so the reads it alone settles are done once here;
        // each used to be a per-option call copying the tier and `p` for its maps.
        let cards = this.card_summary(tier, p, player);
        let before = targets(tier, p);
        let limits = weak_foot_of(tier, p);
        for option in choice.options {
            if this.option_used(tier, p, player, option, choice, cards, before, limits) {
                p = apply_effects(p, tier_id, choice.label, choice.severity, option, choice.from);
                p.taken.push(choice.label);
                break;
            }
        }
    }
    p
}

// Whether `player`, read as `tier` under `p`, exceeds a limit `option` raises once applied
// as `choice`'s pick; `this` is the ruleset. `cards`, `before` and `limits` are the card
// summary, the stat targets and the weak-foot limits under `p`, which `resolve_choices`
// computes once per choice. `applied` is the copy `apply_effects` returns:
// a per-tier value for another tier changes nothing on it, and neither does a replacement
// a later special sets (the `from` gate drops it), so each limit asks for both an excess
// under `p` and a raise under `applied`.
fn option_used(tier, p, player, option, choice, cards, before, limits) {
    let applied = apply_effects(p, tier.id, choice.label, choice.severity, option, choice.from);
    let applied_cards = this.card_summary(tier, applied, player);
    if "stat_bonus" in option {
        let raised = targets(tier, applied);
        for stat in ability_stats() {
            let value = player.stat(stat);
            if value != () && value > before[stat] && raised[stat] > before[stat] {
                return true;
            }
        }
    }
    if "cards" in option && cards.non_free > cards.limit
        && (applied_cards.limit > cards.limit || applied_cards.non_free < cards.non_free) {
        return true;
    }
    for group in table(option, "free").keys() {
        if num(cards.held_by_group, group) > num(cards.free, group)
            && num(applied_cards.free, group) > num(cards.free, group) {
            return true;
        }
    }
    if "free_cards" in option && cards.non_free > cards.limit
        && (applied_cards.limit > cards.limit || applied_cards.non_free < cards.non_free) {
        return true;
    }
    if "a_positions" in option && cards.counted_a > cards.a_allowance
        && applied_cards.a_allowance > cards.a_allowance {
        return true;
    }
    if "max_a_positions" in option && p.max_a_positions != ()
        && cards.a_count > p.max_a_positions
        && num(applied, "max_a_positions") > p.max_a_positions {
        return true;
    }
    if "weak_foot" in option {
        let raised = weak_foot_of(tier, applied);
        if player.weak_foot_usage > num(limits, "usage")
            && num(raised, "usage") > num(limits, "usage") {
            return true;
        }
        if player.weak_foot_accuracy > num(limits, "accuracy")
            && num(raised, "accuracy") > num(limits, "accuracy") {
            return true;
        }
    }
    false
}

// The tier map `tier_id` names; `this` is the ruleset.
fn tier(tier_id) {
    for tier in this.tiers { if tier.id == tier_id { return tier; } }
    ()
}

// ---- Targets and the rating

// The target of every ability stat for a player read as `tier` under `p`: a special's target,
// the tier's own, or its rate, plus the bonuses. One map per tier: computing each stat's
// target on its own would copy the tier and the profile for each of the 25 stats.
fn targets(tier, p) {
    let out = #{};
    let overrides = table(tier, "stats");
    let all = num(p.bonus, "all");
    for stat in ability_stats() {
        let base = if stat in p.targets {
            p.targets[stat]
        } else if stat in overrides {
            overrides[stat]
        } else {
            tier.rate
        };
        out[stat] = base + all + num(p.bonus, stat);
    }
    out
}

// The highest target among the rating stats: what a player of `tier` rates; `this` is the
// ruleset.
fn expected_rating(tier, p) {
    let targets = targets(tier, p);
    let best = 0;
    for stat in this.stats.rating {
        best = max(best, targets[stat]);
    }
    best
}

// The highest of the player's rating stats, those the version lacks skipped; `this` is the
// ruleset.
fn player_rating(player) {
    let best = 0;
    for stat in this.stats.rating {
        let value = player.stat(stat);
        if value != () { best = max(best, value); }
    }
    best
}

// The weak-foot limits: a special's replacement, else the tier's.
fn weak_foot_of(tier, p) {
    if p.weak_foot != () { p.weak_foot } else { table(tier, "weak_foot") }
}

// The band above an `at_most` ability stat's target that is a warning rather
// than an error: the last `stat_warning` effect's, else the tier's.
fn stat_warning_of(tier, p) {
    if p.stat_warning != () { p.stat_warning } else { num(tier, "stat_warning") }
}

// The tier's `key` value plus the specials' effects of the same key.
fn raised_target(tier, p, key) { num(tier, key) + num(p, key) }

// The name-colour codes the tiers set (empty when none does).
fn name_colors() {
    let codes = [];
    for tier in this.tiers {
        if "name_color" in tier && tier.name_color != () { codes.push(tier.name_color); }
    }
    codes
}

// `player`'s tier and profile: the first tier in list order whose `when` holds and whose
// expected rating is at most the player's; else the last tier whose `when` holds; else no tier
// (`tier: ()`); `this` is the ruleset.
fn read_player(team, system, player) {
    let rating = this.player_rating(player);
    let last = #{ player: player, tier: (), profile: () };
    // Once per player rather than per tier per `profile` walk: the `tier_free`
    // `when`s read neither `tier_id` nor `bracket_id`, so their answers are the
    // same for them all.
    let tier_free_whens = this.tier_free_whens(team, system, player);
    for tier in this.tiers {
        let p = this.profile(team, system, player, tier.id, tier_free_whens);
        if !team.condition_holds(system, player, tier.id, p.bracket, table(tier, "when")) {
            continue;
        }
        last = #{ player: player, tier: tier, profile: p };
        if p.recognized_at <= rating { return last; }
    }
    last
}

// ---- The card economy

// The groups holding `card`: `com` for a COM style, the file's groups for the rest.
fn groups_of(groups, card) {
    let found = [];
    if card in com_styles() { found.push("com"); }
    for group in groups.keys() { if card in groups[group] { found.push(group); } }
    found
}

// A player's cards against `tier` under `p`: the held cards, how many are skills and COM
// styles, the free count and the held count per group (a card free by name is not counted
// there), the non-free count and how many of them are skills, the positions rated A and B (in
// `positions()`'s order) and their counts, the A allowance, the extra A positions and the
// card limit; `this` is the ruleset.
fn card_summary(tier, p, player) {
    let held = player.cards;
    let com = com_styles();
    let skills = 0;
    let coms = 0;
    for card in held { if card in com { coms += 1; } else { skills += 1; } }
    let free = #{};
    let tier_free = table(tier, "free");
    for group in tier_free.keys() { free[group] = tier_free[group]; }
    for group in p.free.keys() { free[group] = num(free, group) + p.free[group]; }
    let groups = this.card_groups;
    let held_by_group = #{};
    let remaining = #{};
    for group in free.keys() { remaining[group] = free[group]; }
    let non_free = 0;
    let non_free_skills = 0;
    for card in held {
        if card in p.free_cards { continue; }
        let mine = groups_of(groups, card);
        for group in mine { held_by_group[group] = num(held_by_group, group) + 1; }
        let covered = false;
        for group in mine {
            if num(remaining, group) > 0 {
                remaining[group] -= 1;
                covered = true;
                break;
            }
        }
        if covered { continue; }
        non_free += 1;
        if !(card in com) { non_free_skills += 1; }
    }
    let rated_a = [];
    let rated_b = [];
    for pos in positions() {
        let rating = player.rating_at(pos);
        if rating == "A" { rated_a.push(pos); } else if rating == "B" { rated_b.push(pos); }
    }
    let a_count = rated_a.len();
    let b_count = rated_b.len();
    let counted_a = a_count + (if flag(this.universal, "b_uses_a_allowance") { b_count } else { 0 });
    let a_allowance = num(tier, "a_positions") + p.a_positions;
    let extra = max(0, counted_a - a_allowance);
    #{
        held: held, skills: skills, coms: coms, free: free, held_by_group: held_by_group,
        non_free: non_free, non_free_skills: non_free_skills,
        rated_a: rated_a, rated_b: rated_b, a_count: a_count, b_count: b_count,
        counted_a: counted_a, a_allowance: a_allowance, extra: extra,
        limit: num(tier, "cards") + p.cards - extra,
    }
}

// ---- The per-player checks

// Whether `value` misses `target`: above it when `name` is an `at_most` target, else off it.
fn misses(at_most, name, value, target) {
    if name in at_most { value > target } else { value != target }
}

// Every violation of `player`, read as `tier` under `p`, against the universal rules, the
// tier's targets and limits, the card economy, the height and the specials' forbids, then the
// suggestions; `this` is the ruleset, `room` is `height_room`'s answer for the team.
fn player_checks(team, system, player, tier, p, room) {
    let found = [];
    let slot = player.slot;
    let universal = this.universal;
    let at_most = this.stats.at_most;
    let cards = this.card_summary(tier, p, player);
    // Built in: the version's registered-position and playing-style ranges.
    if player.position == () { found.push(#{ kind: "PositionRange", slot: slot }); }
    if player.playing_style == () { found.push(#{ kind: "PlayingStyleRange", slot: slot }); }
    if flag(universal, "registered_position_a") && player.position != ()
        && player.rating_at(player.position) != "A" {
        found.push(#{ kind: "RegisteredNotA", slot: slot, rated_a: cards.rated_a });
    }
    for preset in list(universal, "fielded_at_a") {
        for pos in team.fielded_positions(player, preset) {
            if player.rating_at(pos) != "A" {
                found.push(#{
                    kind: "FieldedNotA", slot: slot, preset: preset, position: pos,
                    rated_a: cards.rated_a,
                });
            }
        }
    }
    if flag(universal, "no_b_ratings") && cards.b_count > 0 {
        found.push(#{ kind: "BRating", slot: slot, rated_b: cards.rated_b });
    }
    // A GK rating among several A positions: the GK's own second A included.
    if flag(universal, "gk_not_second_a") && cards.a_count > 1 && player.rating_at("GK") == "A" {
        found.push(#{
            kind: "GkSecondA", slot: slot, rated_a: cards.rated_a.filter(|pos| pos != "GK"),
        });
    }
    if "age" in universal && universal.age != () {
        let age = universal.age;
        if player.age < age[0] || player.age > age[1] {
            found.push(#{ kind: "Age", slot: slot, age: player.age, min: age[0], max: age[1] });
        }
    }
    if "weight" in universal && universal.weight != () {
        let rule = universal.weight;
        let low = max(rule.floor, player.height - rule.below);
        let high = max(0, player.height - rule.above);
        if player.weight < low || player.weight > high {
            found.push(#{ kind: "Weight", slot: slot, weight: player.weight, min: low, max: high });
        }
    }
    let targets = targets(tier, p);
    let band = stat_warning_of(tier, p);
    for stat in ability_stats() {
        let value = player.stat(stat);
        if value == () { continue; }
        let target = targets[stat];
        if misses(at_most, stat, value, target) {
            // The band warns only for an `at_most` ability stat; an exact
            // target and a stat past the band err, as they always did.
            let severity = if stat in at_most && value <= target + band { "warning" } else { "error" };
            found.push(#{
                kind: "Stat", slot: slot, stat: stat, value: value, target: target,
                at_most: stat in at_most, severity: severity,
            });
        }
    }
    // The same `at_most` ability stats added up, against the sum of their
    // targets: the band never raises a player overall.
    if flag(tier, "total_within_targets") {
        let total = 0;
        let limit = 0;
        for stat in ability_stats() {
            if !(stat in at_most) { continue; }
            let value = player.stat(stat);
            if value == () { continue; }
            total += value;
            limit += targets[stat];
        }
        if total > limit {
            found.push(#{ kind: "StatTotal", slot: slot, total: total, limit: limit });
        }
    }
    let form = raised_target(tier, p, "form");
    if misses(at_most, "form", player.form, form) {
        found.push(#{ kind: "Form", slot: slot, value: player.form, target: form });
    }
    let injury_resistance = raised_target(tier, p, "injury_resistance");
    if misses(at_most, "injury_resistance", player.injury_resistance, injury_resistance) {
        found.push(#{
            kind: "InjuryResistance", slot: slot, value: player.injury_resistance,
            max: injury_resistance,
        });
    }
    let weak_foot = weak_foot_of(tier, p);
    let usage = num(weak_foot, "usage");
    if misses(at_most, "weak_foot_usage", player.weak_foot_usage, usage) {
        found.push(#{ kind: "WeakFootUsage", slot: slot, value: player.weak_foot_usage, max: usage });
    }
    let accuracy = num(weak_foot, "accuracy");
    if misses(at_most, "weak_foot_accuracy", player.weak_foot_accuracy, accuracy) {
        found.push(#{
            kind: "WeakFootAccuracy", slot: slot, value: player.weak_foot_accuracy, max: accuracy,
        });
    }
    // The name colour: the tier's own code, or none of the codes the
    // tiers set when it has none.
    if "name_color" in tier && tier.name_color != () {
        if player.name_color != tier.name_color {
            found.push(#{
                kind: "NameColor", slot: slot, color: player.name_color,
                expected: tier.name_color,
            });
        }
    } else if player.name_color != () && player.name_color in this.name_colors() {
        found.push(#{ kind: "NameColor", slot: slot, color: player.name_color });
    }
    if cards.non_free > cards.limit {
        found.push(#{ kind: "Cards", slot: slot, non_free: cards.non_free, limit: cards.limit });
    }
    let min_cards = num(tier, "min_cards");
    if cards.non_free_skills + cards.extra < min_cards {
        found.push(#{
            kind: "MinCards", slot: slot, non_free: cards.non_free_skills + cards.extra,
            min: min_cards,
        });
    }
    for required in p.require_cards {
        if !(required.card in cards.held) {
            found.push(#{
                kind: "RequiredCard", slot: slot, card: required.card, severity: required.severity,
            });
        }
    }
    if p.max_a_positions != () && cards.a_count > p.max_a_positions {
        found.push(#{
            kind: "APositions", slot: slot, count: cards.a_count, max: p.max_a_positions,
            rated_a: cards.rated_a,
        });
    }
    if cards.skills > universal.max_skill_cards {
        found.push(#{
            kind: "SkillCardCap", slot: slot, count: cards.skills, max: universal.max_skill_cards,
        });
    }
    if "max_com_styles" in universal && universal.max_com_styles != ()
        && cards.coms > universal.max_com_styles {
        found.push(#{
            kind: "ComStyleCap", slot: slot, count: cards.coms, max: universal.max_com_styles,
        });
    }
    // The height: under `extra_height`, over `max` or below every quota
    // bracket (less the allowance); elsewhere a height no bracket takes.
    // Each hint's ranges carry the allowance, except `max`, which is
    // compared with the height as it is.
    if system != () && "extra_height" in system && system.extra_height != () {
        let floor = this.quota_floor(system);
        if player.height > system.extra_height.max || player.height - p.allowance < floor {
            found.push(#{
                kind: "Height", slot: slot, height: player.height,
                fits: [[floor + p.allowance, system.extra_height.max]], room: false,
            });
        }
    } else if p.bracket == () && this.heights.brackets.len() > 0 {
        let fits = [];
        for range in room.ranges {
            // 0 is an `up_to` bracket's open bottom, no height an allowance moves.
            let low = if range[0] == 0 { 0 } else { range[0] + p.allowance };
            fits.push([low, range[1] + p.allowance]);
        }
        found.push(#{
            kind: "Height", slot: slot, height: player.height, fits: fits, room: room.room,
        });
    }
    for forbid in p.forbids {
        found.push(#{
            kind: "Special", slot: slot, label: forbid.label, text: forbid.text,
            severity: forbid.severity,
        });
    }
    found += this.suggestions(tier, p, player, cards);
    found
}

// An allowance named in `suggestions` the player does not use up, one suggestion each
// (`weak_foot` one per half, usage and accuracy); `this` is the ruleset.
fn suggestions(tier, p, player, cards) {
    let found = [];
    let slot = player.slot;
    for allowance in this.suggestions {
        if allowance == "cards" {
            if cards.non_free < cards.limit {
                found.push(unused(slot, allowance, cards.non_free, cards.limit));
            }
        } else if allowance == "a_positions" {
            if cards.counted_a < cards.a_allowance {
                found.push(unused(slot, allowance, cards.counted_a, cards.a_allowance));
            }
        } else if allowance == "weak_foot" {
            let weak_foot = weak_foot_of(tier, p);
            let usage = num(weak_foot, "usage");
            let accuracy = num(weak_foot, "accuracy");
            if player.weak_foot_usage < usage {
                found.push(unused(slot, "weak_foot_usage", player.weak_foot_usage, usage));
            }
            if player.weak_foot_accuracy < accuracy {
                found.push(unused(slot, "weak_foot_accuracy", player.weak_foot_accuracy, accuracy));
            }
        } else if allowance == "injury_resistance" {
            let target = raised_target(tier, p, "injury_resistance");
            if player.injury_resistance < target {
                found.push(unused(slot, allowance, player.injury_resistance, target));
            }
        } else if allowance == "height" {
            // Below an `up_to` bracket's top, the allowance counted.
            for bracket in this.heights.brackets {
                if bracket.id == p.bracket && "up_to" in bracket
                    && player.height - p.allowance < bracket.up_to {
                    found.push(unused(slot, allowance, player.height, bracket.up_to + p.allowance));
                }
            }
        } else if allowance == "free_cards" {
            let unique = [];
            for card in p.free_cards { if !(card in unique) { unique.push(card); } }
            let held = 0;
            for card in unique { if card in cards.held { held += 1; } }
            if held < unique.len() { found.push(unused(slot, allowance, held, unique.len())); }
        } else if allowance == "choices" {
            for choice in p.choices {
                if !(choice.label in p.taken) {
                    found.push(#{
                        kind: "UnusedChoice", slot: slot, special: choice.label,
                        severity: "suggestion",
                    });
                }
            }
        } else {
            // A card group: its free cards not all held.
            let free = num(cards.free, allowance);
            let held = num(cards.held_by_group, allowance);
            if held < free { found.push(unused(slot, allowance, held, free)); }
        }
    }
    found
}

// An `Unused` suggestion.
fn unused(slot, allowance, used, allowed) {
    #{ kind: "Unused", slot: slot, allowance: allowance, used: used, allowed: allowed, severity: "suggestion" }
}

// ---- The team checks

// The tier counts (`counts_as` folded in, the tier without a count being the rest of the
// squad, the medal tiers' counts matched against the `medal_systems`), the system's bracket
// quotas and, under the last system, the nearest quota system when they find something, the
// captain, the goalkeepers and the team settings for the save's version, as
// `#{ found, medal_system }`: `medal_system` is the label of the medal system the team's
// counts matched, `()` when none did or the ruleset has none. `this` is the ruleset, `read`
// is `read_player`'s result per player, `failed` is `height_reading`'s.
fn team_checks(team, system, read, failed) {
    let found = [];
    let fixed = 0;
    for tier in this.tiers { fixed += num(tier, "count"); }
    // The tiers the medal systems count, skipped in the `TierCount` loop. The team's system
    // is the first whose counts equal the team's counts of every named tier (a tier a
    // system does not name: 0); none matched is one `MedalSystem`, and the rest of the
    // squad is what the team's own named-tier players leave, so a wrong medal count is not
    // reported again as the regulars' `TierCount`.
    let medal_tiers = [];
    for m in this.medal_systems {
        for id in table(m, "counts").keys() {
            if !(id in medal_tiers) { medal_tiers.push(id); }
        }
    }
    let medals = 0;
    let medal_system = ();
    if medal_tiers.len() > 0 {
        let team_counts = #{};
        for r in read {
            if r.tier != () && r.tier.id in medal_tiers {
                team_counts[r.tier.id] = num(team_counts, r.tier.id) + 1;
            }
        }
        let labels = [];
        for m in this.medal_systems {
            labels.push(m.label);
            let counts = table(m, "counts");
            let fits = true;
            for id in medal_tiers {
                if num(counts, id) != num(team_counts, id) { fits = false; break; }
            }
            if fits && medal_system == () { medal_system = m.label; }
        }
        if medal_system == () { found.push(#{ kind: "MedalSystem", systems: labels }); }
        for id in medal_tiers { medals += num(team_counts, id); }
    }
    for tier in this.tiers {
        if "counts_as" in tier && tier.counts_as != () { continue; }
        if tier.id in medal_tiers { continue; }
        let expected = if "count" in tier && tier.count != () {
            tier.count
        } else {
            // Every squad is 23 players.
            23 - fixed - medals
        };
        let count = 0;
        for r in read {
            if r.tier != () && (r.tier.id == tier.id || ("counts_as" in r.tier && r.tier.counts_as == tier.id)) {
                count += 1;
            }
        }
        if count != expected {
            found.push(#{ kind: "TierCount", tier: tier.id, count: count, expected: expected });
        }
    }
    if system != () {
        let height = this.height_findings(system, read);
        found += height;
        if height.len() > 0 && this.is_last_system(system) {
            let nearest = this.nearest_system(failed);
            if nearest != () { found.push(nearest); }
        }
    }
    let universal = this.universal;
    if flag(universal, "captain_required") && team.captain == () {
        found.push(#{ kind: "Captain" });
    }
    let goalkeepers = 0;
    for r in read { if r.player.position == "GK" { goalkeepers += 1; } }
    let min_goalkeepers = num(universal, "min_goalkeepers");
    if goalkeepers < min_goalkeepers {
        found.push(#{ kind: "Goalkeepers", count: goalkeepers, min: min_goalkeepers });
    }
    for entry in this.team_settings {
        let versions = list(entry, "versions");
        if versions.len() > 0 && !(team.version in versions) { continue; }
        // A setting the version lacks (`()`) cannot be checked.
        if "man_marking" in entry && team.man_marking != entry.man_marking {
            found.push(team_setting(entry.label, "man_marking", entry.man_marking));
        }
        if "auto_substitution" in entry && team.auto_substitution != ()
            && (team.auto_substitution != 0) != entry.auto_substitution {
            found.push(team_setting(entry.label, "auto_substitution", entry.auto_substitution));
        }
        if "auto_offside_trap" in entry && team.auto_offside_trap != ()
            && team.auto_offside_trap != entry.auto_offside_trap {
            found.push(team_setting(entry.label, "auto_offside_trap", entry.auto_offside_trap));
        }
        if "auto_preset_change" in entry && team.auto_preset_change != ()
            && team.auto_preset_change != entry.auto_preset_change {
            found.push(team_setting(entry.label, "auto_preset_change", entry.auto_preset_change));
        }
        if "auto_attack_defence_levels" in entry && team.auto_attack_defence_levels != ()
            && team.auto_attack_defence_levels != entry.auto_attack_defence_levels {
            found.push(team_setting(
                entry.label, "auto_attack_defence_levels", entry.auto_attack_defence_levels,
            ));
        }
        if "auto_lineup" in entry && team.auto_lineup != ()
            && team.auto_lineup != entry.auto_lineup {
            found.push(team_setting(entry.label, "auto_lineup", entry.auto_lineup));
        }
        let shapes = list(entry, "forbidden_shapes");
        if shapes.len() > 0 {
            for formation in team.formation_shapes() {
                if formation.shape in shapes {
                    found.push(#{
                        kind: "FormationShape", preset: formation.preset,
                        formation: formation.formation, shape: formation.shape,
                    });
                }
            }
        }
    }
    #{ found: found, medal_system: medal_system }
}

// The heights a player in no bracket could take under `system`, before his allowance, as
// `#{ ranges, room }`: the ranges of each bracket counting fewer players than its quota, and of
// each with no quota, which takes any number, `room: true`; when none has room, every bracket's
// whose quota is above 0, `room: false`. A bracket counts the players read with a tier in it,
// as `height_findings` does. An `up_to` bracket's range starts above the brackets before it,
// or at 0 when it is the first; an `exactly` bracket gives one range per height. A bracket
// with a quota of 0 is left out: no player may take it. `this` is the ruleset, `read` is
// `read_player`'s result per player.
fn height_room(system, read) {
    let open = [];
    let every = [];
    let quotas = if system == () { #{} } else { table(system, "quotas") };
    let floor = 0;
    for bracket in this.heights.brackets {
        let ranges = [];
        if "up_to" in bracket {
            ranges.push([if floor == 0 { 0 } else { floor + 1 }, bracket.up_to]);
            floor = max(floor, bracket.up_to);
        } else {
            for h in bracket.exactly {
                ranges.push([h, h]);
                floor = max(floor, h);
            }
        }
        let quota = if bracket.id in quotas { quotas[bracket.id] } else { () };
        if quota == 0 { continue; }
        every += ranges;
        let count = 0;
        for r in read {
            if r.tier != () && r.profile.bracket == bracket.id { count += 1; }
        }
        if quota == () || count < quota { open += ranges; }
    }
    if open.len() > 0 { #{ ranges: open, room: true } } else { #{ ranges: every, room: false } }
}

// The heights the tiers' `when`s name, each an inclusive `[low, high]` listed once, by its low
// end: a `when`'s own `height_min`/`height_max` and each entry of its `any` list, a lone
// `height_min` running to 255 and a lone `height_max` from 0. A `not` is skipped: it names
// heights the tier refuses. Empty when `height` is among them, the tier then failing on
// another condition. `this` is the ruleset.
fn tier_heights(height) {
    let ranges = [];
    for tier in this.tiers {
        let when = table(tier, "when");
        let conditions = [when];
        conditions += list(when, "any");
        for cond in conditions {
            if !("height_min" in cond) && !("height_max" in cond) { continue; }
            let low = if "height_min" in cond { cond.height_min } else { 0 };
            let high = if "height_max" in cond { cond.height_max } else { 255 };
            if height >= low && height <= high { return []; }
            if !([low, high] in ranges) { ranges.push([low, high]); }
        }
    }
    ranges.sort(|a, b| if a[0] == b[0] { a[1] - b[1] } else { a[0] - b[0] });
    ranges
}

// The lowest height the system's quota brackets take (a pool system's quotas name
// `exactly` brackets of one height); `this` is the ruleset.
fn quota_floor(system) {
    let quotas = table(system, "quotas");
    let floor = ();
    for bracket in this.heights.brackets {
        if bracket.id in quotas && (floor == () || bracket.exactly[0] < floor) {
            floor = bracket.exactly[0];
        }
    }
    floor
}

// The system's bracket quotas against the players read under it: `BracketQuota` per
// bracket whose count differs from its quota, with each counted player as
// `[slot, height read]` (his height less allowance) in roster-slot order. Under
// `extra_height` the brackets are filled tallest first: every player read with a tier, at
// most `max` tall and reaching the lowest quota bracket (his height read), takes the
// tallest bracket with room his height read reaches and draws the centimetres above it
// from the pool, `ExtraHeight` when the draw exceeds `total`, with each draw above 0 as
// `[slot, bracket, cm]` in roster-slot order. Players read at one height are placed from
// the last roster slot up. A player whom every quota bracket he reaches has no room for
// counts toward the tallest of them, past its quota, and draws nothing: any of the
// players at his height could be the one left. `this` is the ruleset, `read` is
// `read_player`'s result per player.
fn height_findings(system, read) {
    let found = [];
    let quotas = table(system, "quotas");
    if "extra_height" in system && system.extra_height != () {
        let pool = system.extra_height;
        // The quota brackets as slots to fill, ascending height like the
        // brackets.
        let slots = [];
        for bracket in this.heights.brackets {
            if !(bracket.id in quotas) { continue; }
            slots.push(#{
                bracket: bracket.id, height: bracket.exactly[0], quota: quotas[bracket.id],
                count: 0, players: [],
            });
        }
        let floor = this.quota_floor(system);
        let placing = [];
        for r in read {
            if r.tier == () { continue; }
            if r.player.height > pool.max { continue; }
            let height = r.player.height - r.profile.allowance;
            if height < floor { continue; }
            placing.push([height, r.player.slot]);
        }
        // Ascending by height, then by slot: read from its end, the tallest come first
        // and players at one height from the last slot up.
        placing.sort(|a, b| if a[0] == b[0] { a[1] - b[1] } else { a[0] - b[0] });
        let drawn = 0;
        let draws = [];
        for i in 0..placing.len() {
            let height = placing[placing.len() - 1 - i][0];
            let player = placing[placing.len() - 1 - i][1];
            let slot = -1;
            let tallest = -1;
            for j in 0..slots.len() {
                let at = slots.len() - 1 - j;
                if slots[at].height > height || slots[at].quota == 0 { continue; }
                if tallest < 0 { tallest = at; }
                if slots[at].count < slots[at].quota {
                    slot = at;
                    break;
                }
            }
            if slot >= 0 {
                let draw = height - slots[slot].height;
                drawn += draw;
                if draw > 0 { draws.push([player, slots[slot].bracket, draw]); }
            } else {
                slot = tallest;
            }
            if slot < 0 { continue; }
            slots[slot].count += 1;
            slots[slot].players.push([player, height]);
        }
        for slot in slots {
            if slot.count != slot.quota {
                slot.players.sort(|a, b| a[0] - b[0]);
                found.push(#{
                    kind: "BracketQuota", system: system.id, bracket: slot.bracket,
                    count: slot.count, quota: slot.quota, players: slot.players,
                });
            }
        }
        if drawn > pool.total {
            draws.sort(|a, b| a[0] - b[0]);
            found.push(#{ kind: "ExtraHeight", used: drawn, total: pool.total, draws: draws });
        }
    } else {
        for bracket in this.heights.brackets {
            if !(bracket.id in quotas) { continue; }
            let players = [];
            for r in read {
                if r.tier != () && r.profile.bracket == bracket.id {
                    players.push([r.player.slot, r.player.height - r.profile.allowance]);
                }
            }
            if players.len() != quotas[bracket.id] {
                found.push(#{
                    kind: "BracketQuota", system: system.id, bracket: bracket.id,
                    count: players.len(), quota: quotas[bracket.id], players: players,
                });
            }
        }
    }
    found
}

// The `NearestSystem` warning for a team whose height checks found something under the last
// system, or `()` when no quota system was tried before it: among `failed`
// (`height_reading`'s), the system nearest the team's total height in centimetres
// (`height_distance`); ties go to the earlier in the file. Counting players short instead
// would name Manlet for a team whose six Giants stand at 194, plainly a Height team. `off`
// is that system's brackets off their quotas as `[bracket, count, quota]`, in the brackets'
// order. `this` is the ruleset.
fn nearest_system(failed) {
    let nearest = ();
    let nearest_distance = 0;
    for tried in failed {
        let distance = this.height_distance(tried.system, tried.read);
        if nearest != () && distance >= nearest_distance { continue; }
        let off = [];
        for finding in tried.findings {
            if finding.kind == "BracketQuota" {
                off.push([finding.bracket, finding.count, finding.quota]);
            }
        }
        nearest = #{
            kind: "NearestSystem", system: tried.system.id, off: off, severity: "warning",
        };
        nearest_distance = distance;
    }
    nearest
}

// A `TeamSetting` violation: `wanted` is the value the entry sets.
fn team_setting(label, setting, wanted) {
    #{ kind: "TeamSetting", label: label, setting: setting, wanted: wanted }
}
