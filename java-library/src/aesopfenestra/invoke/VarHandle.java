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

/** Field and array access with the calls java.util.concurrent makes on java.lang.invoke.VarHandle, on top of sun.misc.Unsafe. */
public final class VarHandle {
    private static final Unsafe U = Unsafe.theUnsafe;
    private final char kind;
    private final long base;
    private final long scale;

    VarHandle(Class<?> type, long base, long scale) {
        this.kind = type == int.class ? 'I' : type == long.class ? 'J' : type == boolean.class ? 'Z' : 'L';
        this.base = base;
        this.scale = scale;
    }

    public static void acquireFence() {}
    public static void releaseFence() {}
    public static void fullFence() {}
    public static void loadLoadFence() {}
    public static void storeStoreFence() {}

    private long at(Object a, int i) {
        if (i < 0 || i >= java.lang.reflect.Array.getLength(a)) throw new ArrayIndexOutOfBoundsException(i);
        return base + i * scale;
    }

    private Object read(Object o, long at) {
        switch (kind) {
            case 'I': return U.getIntVolatile(o, at);
            case 'J': return U.getLongVolatile(o, at);
            case 'Z': return U.getIntVolatile(o, at) != 0;
            default: return U.getObjectVolatile(o, at);
        }
    }

    public Object get(Object o) { return read(o, base); }
    public Object getVolatile(Object o) { return read(o, base); }
    public Object getAcquire(Object o) { return read(o, base); }
    public Object getOpaque(Object o) { return read(o, base); }
    public Object get(Object a, int i) { return read(a, at(a, i)); }
    public Object getVolatile(Object a, int i) { return read(a, at(a, i)); }
    public Object getAcquire(Object a, int i) { return read(a, at(a, i)); }
    public Object getOpaque(Object a, int i) { return read(a, at(a, i)); }

    public void set(Object o, Object v) { U.putObjectVolatile(o, base, v); }
    public void setVolatile(Object o, Object v) { U.putObjectVolatile(o, base, v); }
    public void setRelease(Object o, Object v) { U.putObjectVolatile(o, base, v); }
    public void setOpaque(Object o, Object v) { U.putObjectVolatile(o, base, v); }
    public void set(Object o, int v) { putInt(o, v); }
    public void setVolatile(Object o, int v) { putInt(o, v); }
    public void setRelease(Object o, int v) { putInt(o, v); }
    public void setOpaque(Object o, int v) { putInt(o, v); }
    public void set(Object o, long v) { U.putLongVolatile(o, base, v); }
    public void setVolatile(Object o, long v) { U.putLongVolatile(o, base, v); }
    public void setRelease(Object o, long v) { U.putLongVolatile(o, base, v); }
    public void setOpaque(Object o, long v) { U.putLongVolatile(o, base, v); }
    public void setRelease(Object o, boolean v) { U.putIntVolatile(o, base, v ? 1 : 0); }
    public void setOpaque(Object o, boolean v) { U.putIntVolatile(o, base, v ? 1 : 0); }
    private void putInt(Object o, int v) { if (kind == 'J') U.putLongVolatile(o, base, v); else U.putIntVolatile(o, base, v); }

    public void set(Object a, int i, Object v) { U.putObjectVolatile(a, at(a, i), v); }
    public void setVolatile(Object a, int i, Object v) { U.putObjectVolatile(a, at(a, i), v); }
    public void setRelease(Object a, int i, Object v) { U.putObjectVolatile(a, at(a, i), v); }
    public void setOpaque(Object a, int i, Object v) { U.putObjectVolatile(a, at(a, i), v); }
    public void set(Object a, int i, int v) { U.putIntVolatile(a, at(a, i), v); }
    public void setVolatile(Object a, int i, int v) { U.putIntVolatile(a, at(a, i), v); }
    public void setRelease(Object a, int i, int v) { U.putIntVolatile(a, at(a, i), v); }
    public void setOpaque(Object a, int i, int v) { U.putIntVolatile(a, at(a, i), v); }
    public void set(Object a, int i, long v) { U.putLongVolatile(a, at(a, i), v); }
    public void setVolatile(Object a, int i, long v) { U.putLongVolatile(a, at(a, i), v); }
    public void setRelease(Object a, int i, long v) { U.putLongVolatile(a, at(a, i), v); }
    public void setOpaque(Object a, int i, long v) { U.putLongVolatile(a, at(a, i), v); }

    public boolean compareAndSet(Object o, Object e, Object v) { return U.compareAndSwapObject(o, base, e, v); }
    public boolean compareAndSet(Object o, int e, int v) { return kind == 'J' ? U.compareAndSwapLong(o, base, e, v) : U.compareAndSwapInt(o, base, e, v); }
    public boolean compareAndSet(Object o, long e, long v) { return U.compareAndSwapLong(o, base, e, v); }
    public boolean compareAndSet(Object o, boolean e, boolean v) { return U.compareAndSwapInt(o, base, e ? 1 : 0, v ? 1 : 0); }
    public boolean compareAndSet(Object a, int i, Object e, Object v) { return U.compareAndSwapObject(a, at(a, i), e, v); }
    public boolean compareAndSet(Object a, int i, int e, int v) { return U.compareAndSwapInt(a, at(a, i), e, v); }
    public boolean compareAndSet(Object a, int i, long e, long v) { return U.compareAndSwapLong(a, at(a, i), e, v); }

    public Object compareAndExchange(Object o, Object e, Object v) {
        for (;;) {
            Object now = U.getObjectVolatile(o, base);
            if (now != e || U.compareAndSwapObject(o, base, e, v)) return now;
        }
    }
    public Object compareAndExchange(Object o, int e, int v) {
        for (;;) {
            int now = U.getIntVolatile(o, base);
            if (now != e || U.compareAndSwapInt(o, base, e, v)) return now;
        }
    }
    public Object compareAndExchange(Object o, long e, long v) {
        for (;;) {
            long now = U.getLongVolatile(o, base);
            if (now != e || U.compareAndSwapLong(o, base, e, v)) return now;
        }
    }
    public Object compareAndExchange(Object a, int i, Object e, Object v) {
        long at = at(a, i);
        for (;;) {
            Object now = U.getObjectVolatile(a, at);
            if (now != e || U.compareAndSwapObject(a, at, e, v)) return now;
        }
    }
    public Object compareAndExchange(Object a, int i, int e, int v) {
        long at = at(a, i);
        for (;;) {
            int now = U.getIntVolatile(a, at);
            if (now != e || U.compareAndSwapInt(a, at, e, v)) return now;
        }
    }
    public Object compareAndExchange(Object a, int i, long e, long v) {
        long at = at(a, i);
        for (;;) {
            long now = U.getLongVolatile(a, at);
            if (now != e || U.compareAndSwapLong(a, at, e, v)) return now;
        }
    }

    public Object getAndSet(Object o, Object v) { return U.getAndSetObject(o, base, v); }
    public Object getAndSet(Object o, int v) { return U.getAndSetInt(o, base, v); }
    public Object getAndSet(Object o, long v) { return U.getAndSetLong(o, base, v); }
    public Object getAndSet(Object o, boolean v) { return U.getAndSetInt(o, base, v ? 1 : 0) != 0; }
    public Object getAndSet(Object a, int i, Object v) { return U.getAndSetObject(a, at(a, i), v); }
    public Object getAndSet(Object a, int i, int v) { return U.getAndSetInt(a, at(a, i), v); }
    public Object getAndSet(Object a, int i, long v) { return U.getAndSetLong(a, at(a, i), v); }

    public Object getAndAdd(Object o, int v) { return kind == 'J' ? (Object) U.getAndAddLong(o, base, v) : (Object) U.getAndAddInt(o, base, v); }
    public Object getAndAdd(Object o, long v) { return U.getAndAddLong(o, base, v); }
    public Object getAndAdd(Object a, int i, int v) { return U.getAndAddInt(a, at(a, i), v); }
    public Object getAndAdd(Object a, int i, long v) { return U.getAndAddLong(a, at(a, i), v); }

    public Object getAndBitwiseOr(Object o, int v) {
        for (;;) {
            int now = U.getIntVolatile(o, base);
            if (U.compareAndSwapInt(o, base, now, now | v)) return now;
        }
    }
}
