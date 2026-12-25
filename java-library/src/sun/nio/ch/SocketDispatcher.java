/*
 * Copyright (c) 2000, 2009, Oracle and/or its affiliates. All rights reserved.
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

// Changed by the Aesop Fenestra project, December 2026 (last change 25 December 2026): the engine has no raw memory addresses, so sockets read and write through byte arrays, with their own native functions.

package sun.nio.ch;

import dalvik.system.BlockGuard;

import java.io.*;

/**
 * Allows different platforms to call different native methods
 * for read and write operations.
 */

class SocketDispatcher extends NativeDispatcher
{

    private static final String NO_ADDRESSES = "raw memory addresses are not supported";

    int read(FileDescriptor fd, long address, int len) throws IOException {
        throw new UnsupportedOperationException(NO_ADDRESSES);
    }

    long readv(FileDescriptor fd, long address, int len) throws IOException {
        throw new UnsupportedOperationException(NO_ADDRESSES);
    }

    int write(FileDescriptor fd, long address, int len) throws IOException {
        throw new UnsupportedOperationException(NO_ADDRESSES);
    }

    long writev(FileDescriptor fd, long address, int len) throws IOException {
        throw new UnsupportedOperationException(NO_ADDRESSES);
    }

    int read(FileDescriptor fd, byte[] bytes, int offset, int length) throws IOException {
        // Android-added: BlockGuard support.
        BlockGuard.getThreadPolicy().onNetwork();
        return read0(fd, bytes, offset, length);
    }

    int write(FileDescriptor fd, byte[] bytes, int offset, int length) throws IOException {
        // Android-added: BlockGuard support.
        BlockGuard.getThreadPolicy().onNetwork();
        return write0(fd, bytes, offset, length);
    }

    void close(FileDescriptor fd) throws IOException {
        close0(fd);
    }

    void preClose(FileDescriptor fd) throws IOException {
        preClose0(fd);
    }

    private static native int read0(FileDescriptor fd, byte[] bytes, int offset, int length)
        throws IOException;

    private static native int write0(FileDescriptor fd, byte[] bytes, int offset, int length)
        throws IOException;

    private static native void close0(FileDescriptor fd) throws IOException;

    private static native void preClose0(FileDescriptor fd) throws IOException;
}
