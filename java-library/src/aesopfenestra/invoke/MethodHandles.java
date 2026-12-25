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

package aesopfenestra.invoke;

import sun.misc.Unsafe;

public final class MethodHandles {
    private MethodHandles() {}

    public static Lookup lookup() { return new Lookup(); }

    public static Lookup privateLookupIn(Class<?> target, Lookup caller) throws IllegalAccessException { return caller; }

    public static VarHandle arrayElementVarHandle(Class<?> array) {
        return new VarHandle(array.getComponentType(), Unsafe.theUnsafe.arrayBaseOffset(array), Unsafe.theUnsafe.arrayIndexScale(array));
    }

    public static final class Lookup {
        public VarHandle findVarHandle(Class<?> owner, String name, Class<?> type) throws NoSuchFieldException, IllegalAccessException {
            return new VarHandle(type, Unsafe.theUnsafe.objectFieldOffset(owner.getDeclaredField(name)), 0);
        }
    }
}
