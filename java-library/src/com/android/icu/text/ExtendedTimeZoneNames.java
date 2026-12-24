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

package com.android.icu.text;

public final class ExtendedTimeZoneNames {
  public static native ExtendedTimeZoneNames getInstance(android.icu.util.ULocale locale);
  public native android.icu.text.TimeZoneNames getTimeZoneNames();
  public native Match matchName(CharSequence text, int start, String currentTzId);

  public static final class Match {
    private final int matchLength;
    private final String tzId;
    private final boolean isDst;

    private Match(int matchLength, String tzId, boolean isDst) {
      this.matchLength = matchLength;
      this.tzId = tzId;
      this.isDst = isDst;
    }

    public int getMatchLength() {
      return matchLength;
    }

    public String getTzId() {
      return tzId;
    }

    public boolean isDst() {
      return isDst;
    }
  }
}
