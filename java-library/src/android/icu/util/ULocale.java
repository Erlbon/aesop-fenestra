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

package android.icu.util;

public final class ULocale {
  public ULocale(String id) {}
  public static native ULocale forLocale(java.util.Locale locale);
  public static native ULocale addLikelySubtags(ULocale locale);
  public native ULocale setKeywordValue(String key, String value);
  public native String getCountry();
  public native String getName();
  public native java.util.Locale toLocale();
  public native String toLanguageTag();
  public static native String toLegacyType(String keyword, String value);

  public static final class Builder {
    public native Builder setRegion(String region);
    public native ULocale build();
  }
}
