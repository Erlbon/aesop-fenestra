/*
 * Copyright (C) 2026 the Aesop Fenestra authors
 *
 * This code is free software; you can redistribute it and/or modify it
 * under the terms of the GNU General Public License version 2 only, as
 * published by the Free Software Foundation.  The Aesop Fenestra authors
 * designate this particular file as subject to the "Classpath" exception
 * as provided in the file LICENSE-GPL-2.0-with-Classpath-exception.txt
 * in the java-library folder of this repository.
 *
 * This code is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License
 * version 2 for more details (a copy is included in the file
 * LICENSE-GPL-2.0-with-Classpath-exception.txt).
 *
 * You should have received a copy of the GNU General Public License version
 * 2 along with this work; if not, write to the Free Software Foundation,
 * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
 */

package android.icu.text;

import java.text.CharacterIterator;
import java.text.ParseException;
import java.util.Locale;
import java.util.Objects;

public class RuleBasedCollator extends Collator {
    private static final int STRENGTH_ATTRIBUTE = 5;
    private static final int DECOMPOSITION_ATTRIBUTE = 4;
    private static final int NO_RULES_ERROR = -2;

    private final String locale;
    private final String rules;
    private int strength;
    private int decomposition;

    RuleBasedCollator(Locale locale) {
        this(locale.toLanguageTag(), "");
    }

    public RuleBasedCollator(String rules) throws Exception {
        this("", checked(rules));
    }

    private static String checked(String rules) throws Exception {
        int errorOffset = rulesErrorOffset(rules);
        if (errorOffset != NO_RULES_ERROR) {
            throw new ParseException("Invalid collation rules", errorOffset);
        }
        return rules;
    }

    private RuleBasedCollator(String locale, String rules) {
        this.locale = locale;
        this.rules = rules;
        this.strength = attribute(locale, rules, STRENGTH_ATTRIBUTE);
        this.decomposition = attribute(locale, rules, DECOMPOSITION_ATTRIBUTE);
    }

    static native String[] availableLocales();

    private static native int rulesErrorOffset(String rules);

    private static native int[] elements(String locale, String rules, int strength, int decomposition,
            String source);

    private static native int maxExpansion(String locale, String rules, int strength, int decomposition,
            int order);

    int[] elementsOf(String source) {
        return elements(locale, rules, strength, decomposition, source);
    }

    int maxExpansionOf(int order) {
        return maxExpansion(locale, rules, strength, decomposition, order);
    }

    private static native int attribute(String locale, String rules, int attribute);

    private static native int compare(String locale, String rules, int strength, int decomposition,
            String source, String target);

    private static native byte[] sortKey(String locale, String rules, int strength, int decomposition,
            String source);

    public String getRules() {
        return rules;
    }

    public CollationElementIterator getCollationElementIterator(String source) {
        return new CollationElementIterator(this, source);
    }

    public CollationElementIterator getCollationElementIterator(CharacterIterator source) {
        return new CollationElementIterator(this, textOf(source));
    }

    static String textOf(CharacterIterator source) {
        StringBuilder text = new StringBuilder();
        for (char c = source.first(); c != CharacterIterator.DONE; c = source.next()) {
            text.append(c);
        }
        return text.toString();
    }

    public int compare(String source, String target) {
        return compare(locale, rules, strength, decomposition, source, target);
    }

    public CollationKey getCollationKey(String source) {
        if (source == null) {
            return null;
        }
        return new CollationKey(source, sortKey(locale, rules, strength, decomposition, source));
    }

    public int getStrength() {
        return strength;
    }

    public void setStrength(int newStrength) {
        if (newStrength != PRIMARY && newStrength != SECONDARY && newStrength != TERTIARY
                && newStrength != QUATERNARY && newStrength != IDENTICAL) {
            throw new IllegalArgumentException("Incorrect comparison level.");
        }
        strength = newStrength;
    }

    public int getDecomposition() {
        return decomposition;
    }

    public void setDecomposition(int newDecomposition) {
        if (newDecomposition != NO_DECOMPOSITION && newDecomposition != CANONICAL_DECOMPOSITION) {
            throw new IllegalArgumentException("Wrong decomposition mode.");
        }
        decomposition = newDecomposition;
    }

    public boolean equals(Object other) {
        if (this == other) {
            return true;
        }
        if (!(other instanceof RuleBasedCollator)) {
            return false;
        }
        RuleBasedCollator that = (RuleBasedCollator) other;
        return locale.equals(that.locale) && rules.equals(that.rules)
                && strength == that.strength && decomposition == that.decomposition;
    }

    public int hashCode() {
        return Objects.hash(locale, rules, strength, decomposition);
    }
}
