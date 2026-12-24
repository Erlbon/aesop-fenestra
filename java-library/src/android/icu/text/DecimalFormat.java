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

import java.text.AttributedCharacterIterator;
import java.text.FieldPosition;
import java.text.ParsePosition;

public class DecimalFormat extends NumberFormat implements Cloneable {
  public native StringBuffer format(double number, StringBuffer result, FieldPosition position);
  public native StringBuffer format(long number, StringBuffer result, FieldPosition position);
  public native StringBuffer format(java.math.BigInteger number, StringBuffer result, FieldPosition position);
  public native StringBuffer format(java.math.BigDecimal number, StringBuffer result, FieldPosition position);
  public native AttributedCharacterIterator formatToCharacterIterator(Object number);
  public native Number parse(String text, ParsePosition position);
  public native void applyPattern(String pattern);
  public native void applyLocalizedPattern(String pattern);
  public native String toPattern();
  public native String toLocalizedPattern();
  public native DecimalFormatSymbols getDecimalFormatSymbols();
  public native void setDecimalFormatSymbols(DecimalFormatSymbols symbols);
  public native String getPositivePrefix();
  public native void setPositivePrefix(String value);
  public native String getNegativePrefix();
  public native void setNegativePrefix(String value);
  public native String getPositiveSuffix();
  public native void setPositiveSuffix(String value);
  public native String getNegativeSuffix();
  public native void setNegativeSuffix(String value);
  public native int getMultiplier();
  public native void setMultiplier(int value);
  public native boolean isGroupingUsed();
  public native void setGroupingUsed(boolean value);
  public native int getGroupingSize();
  public native void setGroupingSize(int value);
  public native boolean isDecimalSeparatorAlwaysShown();
  public native void setDecimalSeparatorAlwaysShown(boolean value);
  public native boolean isParseBigDecimal();
  public native void setParseBigDecimal(boolean value);
  public native boolean isParseIntegerOnly();
  public native void setParseIntegerOnly(boolean value);
  public native int getMaximumIntegerDigits();
  public native void setMaximumIntegerDigits(int value);
  public native int getMinimumIntegerDigits();
  public native void setMinimumIntegerDigits(int value);
  public native int getMaximumFractionDigits();
  public native void setMaximumFractionDigits(int value);
  public native int getMinimumFractionDigits();
  public native void setMinimumFractionDigits(int value);
  public native int getRoundingMode();
  public native void setRoundingMode(int value);
  public native java.math.BigDecimal getRoundingIncrement();
  public native Object clone();
}
