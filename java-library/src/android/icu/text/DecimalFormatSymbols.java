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

public class DecimalFormatSymbols {
  public static final int CURRENCY_SPC_INSERT = 2;
  public DecimalFormatSymbols(java.util.Locale locale) {}
  public static native DecimalFormatSymbols getInstance(java.util.Locale locale);
  public native java.util.Locale getLocale();
  public native char getZeroDigit();
  public native void setZeroDigit(char value);
  public native char getDigit();
  public native void setDigit(char value);
  public native void setPlusSign(char value);
  public native char getDecimalSeparator();
  public native void setDecimalSeparator(char value);
  public native String getDecimalSeparatorString();
  public native char getGroupingSeparator();
  public native void setGroupingSeparator(char value);
  public native char getPatternSeparator();
  public native void setPatternSeparator(char value);
  public native String getPercentString();
  public native void setPercentString(String value);
  public native String getPerMillString();
  public native void setPerMillString(String value);
  public native char getMonetaryDecimalSeparator();
  public native void setMonetaryDecimalSeparator(char value);
  public native char getMonetaryGroupingSeparator();
  public native void setMonetaryGroupingSeparator(char value);
  public native String getMonetaryGroupingSeparatorString();
  public native String getMinusSignString();
  public native void setMinusSignString(String value);
  public native String getInfinity();
  public native void setInfinity(String value);
  public native String getNaN();
  public native void setNaN(String value);
  public native String getExponentSeparator();
  public native void setExponentSeparator(String value);
  public native void setPatternForCurrencySpacing(int item, boolean beforeCurrency, String pattern);
  public native android.icu.util.Currency getCurrency();
  public native void setCurrency(android.icu.util.Currency value);
  public native String getCurrencySymbol();
  public native void setCurrencySymbol(String value);
  public native String getInternationalCurrencySymbol();
  public native void setInternationalCurrencySymbol(String value);
}
