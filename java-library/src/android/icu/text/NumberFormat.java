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

public abstract class NumberFormat {
  public static final int NUMBERSTYLE = 0, CURRENCYSTYLE = 1, PERCENTSTYLE = 2;
  public static native NumberFormat getInstance(java.util.Locale locale, int choice);

  public static class Field extends java.text.Format.Field {
    public static final Field SIGN = new Field("sign");
    public static final Field INTEGER = new Field("integer");
    public static final Field FRACTION = new Field("fraction");
    public static final Field EXPONENT = new Field("exponent");
    public static final Field EXPONENT_SIGN = new Field("exponent sign");
    public static final Field EXPONENT_SYMBOL = new Field("exponent symbol");
    public static final Field DECIMAL_SEPARATOR = new Field("decimal separator");
    public static final Field GROUPING_SEPARATOR = new Field("grouping separator");
    public static final Field PERCENT = new Field("percent");
    public static final Field PERMILLE = new Field("per mille");
    public static final Field CURRENCY = new Field("currency");

    protected Field(String name) {
      super(name);
    }
  }
}
