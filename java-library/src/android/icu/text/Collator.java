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

import java.util.Comparator;
import java.util.Locale;

public abstract class Collator implements Comparator<Object>, Cloneable {
    public static final int PRIMARY = 0;
    public static final int SECONDARY = 1;
    public static final int TERTIARY = 2;
    public static final int QUATERNARY = 3;
    public static final int IDENTICAL = 15;
    public static final int NO_DECOMPOSITION = 16;
    public static final int CANONICAL_DECOMPOSITION = 17;

    protected Collator() {
    }

    public static final Collator getInstance() {
        return getInstance(Locale.getDefault());
    }

    public static final Collator getInstance(Locale locale) {
        return new RuleBasedCollator(locale);
    }

    public static Locale[] getAvailableLocales() {
        String[] ids = RuleBasedCollator.availableLocales();
        Locale[] locales = new Locale[ids.length];
        for (int i = 0; i < ids.length; i++) {
            locales[i] = Locale.forLanguageTag(ids[i].replace('_', '-'));
        }
        return locales;
    }

    public abstract int compare(String source, String target);

    public int compare(Object source, Object target) {
        return compare((String) source, (String) target);
    }

    public boolean equals(String source, String target) {
        return compare(source, target) == 0;
    }

    public abstract CollationKey getCollationKey(String source);

    public abstract int getStrength();

    public abstract void setStrength(int newStrength);

    public abstract int getDecomposition();

    public abstract void setDecomposition(int decomposition);

    public Object clone() {
        try {
            return super.clone();
        } catch (CloneNotSupportedException e) {
            throw new AssertionError(e);
        }
    }
}
