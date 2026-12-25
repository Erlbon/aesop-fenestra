/*
 * Copyright (c) 2000, 2013, Oracle and/or its affiliates. All rights reserved.
 * DO NOT ALTER OR REMOVE COPYRIGHT NOTICES OR THIS FILE HEADER.
 *
 * This code is free software; you can redistribute it and/or modify it
 * under the terms of the GNU General Public License version 2 only, as
 * published by the Free Software Foundation.  Oracle designates this
 * particular file as subject to the "Classpath" exception as provided
 * by Oracle in the LICENSE file that accompanied this code.
 *
 * This code is distributed in the hope that it will be useful, but WITHOUT
 * ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or
 * FITNESS FOR A PARTICULAR PURPOSE.  See the GNU General Public License
 * version 2 for more details (a copy is included in the LICENSE file that
 * accompanied this code).
 *
 * You should have received a copy of the GNU General Public License version
 * 2 along with this work; if not, write to the Free Software Foundation,
 * Inc., 51 Franklin St, Fifth Floor, Boston, MA 02110-1301 USA.
 *
 * Please contact Oracle, 500 Oracle Parkway, Redwood Shores, CA 94065 USA
 * or visit www.oracle.com if you need additional information or have any
 * questions.
 */

// Changed by the Aesop Fenestra project, December 2026 (last change 25 December 2026): the engine has no raw memory addresses and no native iovec, so buffers are read and written through byte arrays one buffer at a time, and the file descriptor number is read in Java.

package sun.nio.ch;

import java.io.FileDescriptor;
import java.io.IOException;
import java.nio.ByteBuffer;


/**
 * File-descriptor based I/O utilities that are shared by NIO classes.
 */

public class IOUtil {

    static final int IOV_MAX = 1024;

    private IOUtil() { }                // No instantiation

    static int write(FileDescriptor fd, ByteBuffer src, long position,
                     NativeDispatcher nd)
        throws IOException
    {
        int pos = src.position();
        int rem = src.remaining();
        if (rem == 0)
            return 0;
        byte[] bytes = new byte[rem];
        src.get(bytes);
        src.position(pos);
        int written = nd.write(fd, bytes, 0, rem);
        if (written > 0)
            src.position(pos + written);
        return written;
    }

    static long write(FileDescriptor fd, ByteBuffer[] bufs, NativeDispatcher nd)
        throws IOException
    {
        return write(fd, bufs, 0, bufs.length, nd);
    }

    static long write(FileDescriptor fd, ByteBuffer[] bufs, int offset, int length,
                      NativeDispatcher nd)
        throws IOException
    {
        long total = 0;
        for (int i = offset; i < offset + length; i++) {
            int rem = bufs[i].remaining();
            if (rem == 0)
                continue;
            int n = write(fd, bufs[i], -1, nd);
            if (n <= 0)
                return total > 0 ? total : n;
            total += n;
            if (n < rem)
                break;
        }
        return total;
    }

    static int read(FileDescriptor fd, ByteBuffer dst, long position,
                    NativeDispatcher nd)
        throws IOException
    {
        if (dst.isReadOnly())
            throw new IllegalArgumentException("Read-only buffer");
        int rem = dst.remaining();
        if (rem == 0)
            return 0;
        byte[] bytes = new byte[rem];
        int n = nd.read(fd, bytes, 0, rem);
        if (n > 0)
            dst.put(bytes, 0, n);
        return n;
    }

    static long read(FileDescriptor fd, ByteBuffer[] bufs, NativeDispatcher nd)
        throws IOException
    {
        return read(fd, bufs, 0, bufs.length, nd);
    }

    static long read(FileDescriptor fd, ByteBuffer[] bufs, int offset, int length,
                     NativeDispatcher nd)
        throws IOException
    {
        long total = 0;
        for (int i = offset; i < offset + length; i++) {
            int rem = bufs[i].remaining();
            if (rem == 0)
                continue;
            int n = read(fd, bufs[i], -1, nd);
            if (n <= 0)
                return total > 0 ? total : n;
            total += n;
            if (n < rem)
                break;
        }
        return total;
    }

    public static FileDescriptor newFD(int i) {
        FileDescriptor fd = new FileDescriptor();
        setfdVal(fd, i);
        return fd;
    }

    /**
     * Returns two file descriptors for a pipe encoded in a long.
     * The read end of the pipe is returned in the high 32 bits,
     * while the write end is returned in the low 32 bits.
     */
    static native long makePipe(boolean blocking);

    static native boolean drain(int fd) throws IOException;

    static native void closeIntFD(int fd) throws IOException;

    public static native void configureBlocking(FileDescriptor fd,
                                                boolean blocking)
        throws IOException;

    public static int fdVal(FileDescriptor fd) {
        return fd.getInt$();
    }

    static void setfdVal(FileDescriptor fd, int value) {
        fd.setInt$(value);
    }

}
