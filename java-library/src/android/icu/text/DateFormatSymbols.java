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

public class DateFormatSymbols {
  public static final int FORMAT = 0, STANDALONE = 1, ABBREVIATED = 0, WIDE = 1, NARROW = 2, SHORT = 3;
  public DateFormatSymbols(android.icu.util.ULocale locale) {}
  public DateFormatSymbols(Class<? extends android.icu.util.Calendar> calendar, java.util.Locale locale) {}
  public native String[] getMonths(int context, int width);
  public native String[] getWeekdays(int context, int width);
  public native String[] getQuarters(int context, int width);
  public native String[] getEras();
  public native String[] getEraNames();
  public native String[] getNarrowEras();
  public native String[] getAmPmStrings();
}
