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

import java.util.Arrays;

public final class CollationKey implements Comparable<CollationKey> {
    private final String source;
    private final byte[] key;

    public CollationKey(String source, byte[] key) {
        this.source = source;
        this.key = key;
    }

    public String getSourceString() {
        return source;
    }

    public byte[] toByteArray() {
        return key.clone();
    }

    public int compareTo(CollationKey other) {
        int length = Math.min(key.length, other.key.length);
        for (int i = 0; i < length; i++) {
            int difference = (key[i] & 0xff) - (other.key[i] & 0xff);
            if (difference != 0) {
                return difference < 0 ? -1 : 1;
            }
        }
        return Integer.compare(key.length, other.key.length);
    }

    public boolean equals(Object other) {
        return other instanceof CollationKey && compareTo((CollationKey) other) == 0;
    }

    public boolean equals(CollationKey other) {
        return other != null && compareTo(other) == 0;
    }

    public int hashCode() {
        return Arrays.hashCode(key);
    }
}
