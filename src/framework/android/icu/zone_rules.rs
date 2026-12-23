use crate::dex_interpreter::DexValue;
use crate::error::Result;
use crate::framework::vm::FrameworkVm;
use crate::icu::{self, ZoneTransition};

const ZONE_OFFSET: &str = "Ljava/time/ZoneOffset;";
const TRANSITION_RULE: &str = "Ljava/time/zone/ZoneOffsetTransitionRule;";
const TIME_DEFINITION: &str = "Ljava/time/zone/ZoneOffsetTransitionRule$TimeDefinition;";
const FROM_MILLIS: i64 = -8_520_336_000_000;
const RULES_FROM_MILLIS: i64 = 2_145_916_800_000;
const TO_MILLIS: i64 = 4_102_444_800_000;
const SECONDS_PER_DAY: i64 = 86_400;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct YearlyRule {
    pub(super) month: i32,
    pub(super) day_of_month_indicator: i32,
    pub(super) day_of_week: i32,
    pub(super) second_of_day: i64,
    pub(super) standard: i32,
    pub(super) before: i32,
    pub(super) after: i32,
}

struct LocalTransition {
    year: i64,
    month: i32,
    day: i32,
    month_length: i32,
    day_of_week: i32,
    second_of_day: i64,
    offsets: [i32; 3],
}

fn local_transition(transition: &ZoneTransition, before: i32) -> LocalTransition {
    let local_second = transition.epoch_millis.div_euclid(1000) + i64::from(before);
    let epoch_day = local_second.div_euclid(SECONDS_PER_DAY);
    let (year, month, day) = civil_from_epoch_day(epoch_day);
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    LocalTransition {
        year,
        month: month as i32,
        day: day as i32,
        month_length: (epoch_day_from_civil(next_year, next_month, 1)
            - epoch_day_from_civil(year, month, 1)) as i32,
        day_of_week: (epoch_day + 3).rem_euclid(7) as i32 + 1,
        second_of_day: local_second.rem_euclid(SECONDS_PER_DAY),
        offsets: [
            transition.after.standard_millis / 1000,
            before,
            total_seconds(transition),
        ],
    }
}

fn total_seconds(transition: &ZoneTransition) -> i32 {
    (transition.after.standard_millis + transition.after.daylight_millis) / 1000
}

fn civil_from_epoch_day(epoch_day: i64) -> (i64, i64, i64) {
    let shifted = epoch_day + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day_of_year - (153 * shifted_month + 2) / 5 + 1)
}

fn epoch_day_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

pub(super) fn yearly_rules(
    transitions: &[ZoneTransition],
    mut before: i32,
) -> Option<Vec<YearlyRule>> {
    let mut locals = Vec::with_capacity(transitions.len());
    for transition in transitions {
        locals.push(local_transition(transition, before));
        before = total_seconds(transition);
    }
    let first_year = locals.first()?.year;
    let per_year = locals
        .iter()
        .take_while(|local| local.year == first_year)
        .count();
    let years: Vec<&[LocalTransition]> = locals.chunks(per_year).collect();
    if years.iter().enumerate().any(|(index, year)| {
        year.len() != per_year
            || year
                .iter()
                .any(|local| local.year != first_year + index as i64)
    }) {
        return None;
    }
    (0..per_year)
        .map(|position| yearly_rule(years.iter().map(|year| &year[position])))
        .collect()
}

fn yearly_rule<'a>(
    mut occurrences: impl Iterator<Item = &'a LocalTransition> + Clone,
) -> Option<YearlyRule> {
    let mut all = occurrences.clone();
    let first = occurrences.next()?;
    if !occurrences.all(|local| {
        local.month == first.month
            && local.day_of_week == first.day_of_week
            && local.second_of_day == first.second_of_day
            && local.offsets == first.offsets
    }) {
        return None;
    }
    let earliest = all.clone().map(|local| local.day).min()?;
    let latest = all.clone().map(|local| local.day).max()?;
    let day_of_month_indicator = if all.all(|local| local.day > local.month_length - 7) {
        -1
    } else if latest - earliest <= 6 {
        earliest
    } else {
        return None;
    };
    let [standard, before, after] = first.offsets;
    Some(YearlyRule {
        month: first.month,
        day_of_month_indicator,
        day_of_week: first.day_of_week,
        second_of_day: first.second_of_day,
        standard,
        before,
        after,
    })
}

fn offset_value(vm: &dyn FrameworkVm, seconds: i32, depth: usize) -> Result<DexValue> {
    vm.call_java_static(
        ZONE_OFFSET,
        "ofTotalSeconds",
        &["I"],
        ZONE_OFFSET,
        &[DexValue::Int(seconds)],
        depth,
    )
}

fn rule_value(vm: &dyn FrameworkVm, rule: &YearlyRule, depth: usize) -> Result<DexValue> {
    let numbered = |class_descriptor: &str, number: i32| {
        vm.call_java_static(
            class_descriptor,
            "of",
            &["I"],
            class_descriptor,
            &[DexValue::Int(number)],
            depth,
        )
    };
    let time = vm.call_java_static(
        "Ljava/time/LocalTime;",
        "ofSecondOfDay",
        &["J"],
        "Ljava/time/LocalTime;",
        &[
            DexValue::Long(rule.second_of_day),
            DexValue::Long(rule.second_of_day),
        ],
        depth,
    )?;
    vm.call_java_static(
        TRANSITION_RULE,
        "of",
        &[
            "Ljava/time/Month;",
            "I",
            "Ljava/time/DayOfWeek;",
            "Ljava/time/LocalTime;",
            "Z",
            TIME_DEFINITION,
            ZONE_OFFSET,
            ZONE_OFFSET,
            ZONE_OFFSET,
        ],
        TRANSITION_RULE,
        &[
            numbered("Ljava/time/Month;", rule.month)?,
            DexValue::Int(rule.day_of_month_indicator),
            numbered("Ljava/time/DayOfWeek;", rule.day_of_week)?,
            time,
            DexValue::Int(0),
            vm.java_static_field(TIME_DEFINITION, "WALL", TIME_DEFINITION, depth)?,
            offset_value(vm, rule.standard, depth)?,
            offset_value(vm, rule.before, depth)?,
            offset_value(vm, rule.after, depth)?,
        ],
        depth,
    )
}

// cite: libcore ZoneRules.java#ZoneRules, standardTransitions, standardOffsets, savingsInstantTransitions, wallOffsets, lastRules
pub(super) fn create(
    vm: &dyn FrameworkVm,
    zone_id: &str,
    depth: usize,
) -> Result<Option<DexValue>> {
    let Some((first, mut transitions)) = icu::zone_transitions(zone_id, FROM_MILLIS, TO_MILLIS)
    else {
        return Ok(None);
    };
    let split =
        transitions.partition_point(|transition| transition.epoch_millis < RULES_FROM_MILLIS);
    let first_total = (first.standard_millis + first.daylight_millis) / 1000;
    let before_split = split
        .checked_sub(1)
        .map_or(first_total, |index| total_seconds(&transitions[index]));
    let rules = yearly_rules(&transitions[split..], before_split).unwrap_or_default();
    if !rules.is_empty() {
        transitions.truncate(split);
    }

    let mut standard = (Vec::new(), vec![first.standard_millis / 1000]);
    let mut wall = (Vec::new(), vec![first_total]);
    for transition in &transitions {
        let second = transition.epoch_millis.div_euclid(1000);
        for (list, offset) in [
            (&mut standard, transition.after.standard_millis / 1000),
            (&mut wall, total_seconds(transition)),
        ] {
            if list.1.last() != Some(&offset) {
                list.0.push(DexValue::Long(second));
                list.1.push(offset);
            }
        }
    }
    let offsets = |seconds: Vec<i32>| -> Result<DexValue> {
        let values = seconds
            .into_iter()
            .map(|seconds| offset_value(vm, seconds, depth))
            .collect::<Result<Vec<_>>>()?;
        Ok(vm.allocate_filled_array(format!("[{ZONE_OFFSET}"), values))
    };
    let rules = rules
        .iter()
        .map(|rule| rule_value(vm, rule, depth))
        .collect::<Result<Vec<_>>>()?;
    let zone_offsets = format!("[{ZONE_OFFSET}");
    let transition_rules = format!("[{TRANSITION_RULE}");
    vm.new_java_object(
        "Ljava/time/zone/ZoneRules;",
        &["[J", &zone_offsets, "[J", &zone_offsets, &transition_rules],
        &[
            vm.allocate_filled_array("[J".to_owned(), standard.0),
            offsets(standard.1)?,
            vm.allocate_filled_array("[J".to_owned(), wall.0),
            offsets(wall.1)?,
            vm.allocate_filled_array(transition_rules.clone(), rules),
        ],
        depth,
    )
    .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oslo_transitions_after_2037_reduce_to_the_eu_last_sunday_rules() {
        let (_, transitions) =
            icu::zone_transitions("Europe/Oslo", RULES_FROM_MILLIS, TO_MILLIS).unwrap();
        let rule = |month, before, after| YearlyRule {
            month,
            day_of_month_indicator: -1,
            day_of_week: 7,
            second_of_day: if month == 3 { 7200 } else { 10_800 },
            standard: 3600,
            before,
            after,
        };
        assert_eq!(
            yearly_rules(&transitions, 3600),
            Some(vec![rule(3, 3600, 7200), rule(10, 7200, 3600)])
        );
    }

    #[test]
    fn new_york_transitions_after_2037_reduce_to_second_and_first_sunday() {
        let (_, transitions) =
            icu::zone_transitions("America/New_York", RULES_FROM_MILLIS, TO_MILLIS).unwrap();
        let days: Vec<_> = yearly_rules(&transitions, -18_000)
            .unwrap()
            .into_iter()
            .map(|rule| (rule.month, rule.day_of_month_indicator, rule.day_of_week))
            .collect();
        assert_eq!(days, [(3, 8, 7), (11, 1, 7)]);
    }
}
