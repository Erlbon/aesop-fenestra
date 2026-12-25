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

public abstract class TimeZone {
  public enum SystemTimeZoneType { ANY, CANONICAL, CANONICAL_LOCATION }
  public static final String UNKNOWN_ZONE_ID = "Etc/Unknown";
  public static native java.util.Set<String> getAvailableIDs(SystemTimeZoneType type, String region, Integer rawOffset);
  public static native String getTZDataVersion();
  public static native String getCanonicalID(String id);
  public static native String getCanonicalID(String id, boolean[] isSystemID);
}
