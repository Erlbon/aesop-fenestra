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

public final class CollationElementIterator {
    public static final int NULLORDER = 0xffffffff;

    private static final int WIDTH = 2;

    private final RuleBasedCollator collator;
    private int textLength;
    private int[] elements;
    private int position;

    CollationElementIterator(RuleBasedCollator collator, String source) {
        this.collator = collator;
        setText(source);
    }

    public static int primaryOrder(int order) {
        return (order >>> 16) & 0xffff;
    }

    public static int secondaryOrder(int order) {
        return (order >>> 8) & 0xff;
    }

    public static int tertiaryOrder(int order) {
        return order & 0xff;
    }

    public void reset() {
        position = 0;
    }

    public int next() {
        if (position == elements.length / WIDTH) {
            return NULLORDER;
        }
        return elements[WIDTH * position++];
    }

    public int previous() {
        if (position == 0) {
            return NULLORDER;
        }
        return elements[WIDTH * --position];
    }

    public void setOffset(int offset) {
        position = 0;
        while (position < elements.length / WIDTH && elements[WIDTH * position + 1] < offset) {
            position++;
        }
    }

    public int getOffset() {
        if (position == elements.length / WIDTH) {
            return textLength;
        }
        return elements[WIDTH * position + 1];
    }

    public int getMaxExpansion(int order) {
        return collator.maxExpansionOf(order);
    }

    public void setText(String source) {
        textLength = source.length();
        elements = collator.elementsOf(source);
        position = 0;
    }

    public void setText(CharacterIterator source) {
        setText(RuleBasedCollator.textOf(source));
    }
}
