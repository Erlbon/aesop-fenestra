import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileNotFoundException;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.nio.ByteBuffer;
import java.nio.channels.AsynchronousFileChannel;
import java.nio.channels.CompletionHandler;
import java.nio.channels.OverlappingFileLockException;
import java.nio.file.FileStore;
import java.nio.file.FileSystems;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;
import java.nio.file.StandardWatchEventKinds;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.TimeUnit;
import java.util.regex.Pattern;
import java.util.regex.PatternSyntaxException;
import java.util.zip.CRC32;
import java.util.zip.Deflater;
import java.util.zip.Inflater;

public final class LibraryCorners {
    record Point(int x, long y, boolean on, String name, double[] values) implements Serializable {}

    enum Mood { CALM, LOUD }

    static class Base {
        int made = 5;
    }

    static class Item extends Base implements Serializable {
        private static final long serialVersionUID = 1;
        final String name;
        transient String secret = "secret";
        Mood mood = Mood.LOUD;
        Map<String, Integer> counts = new HashMap<>(Map.of("two", 2));
        Item self = this;

        Item(String name) {
            this.name = name;
            made = 9;
        }

        private void writeObject(ObjectOutputStream out) throws IOException {
            out.defaultWriteObject();
            out.writeInt(3);
        }

        private void readObject(ObjectInputStream in) throws IOException, ClassNotFoundException {
            in.defaultReadObject();
            secret = "read " + in.readInt();
        }
    }

    static String objects() throws Exception {
        List<Object> written = new ArrayList<>();
        written.add(new Item("lamp"));
        written.add("text");
        written.add(12L);
        written.add(new int[] {1, 2});
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(written);
        }
        byte[] stream = bytes.toByteArray();
        List<?> read = (List<?>) new ObjectInputStream(new ByteArrayInputStream(stream)).readObject();
        Item item = (Item) read.get(0);
        return item.made + " " + item.name + " " + item.secret + " " + (item.mood == Mood.LOUD)
                + " " + item.counts.get("two") + " " + (item.self == item) + " " + read.get(1)
                + " " + read.get(2) + " " + ((int[]) read.get(3))[1];
    }

    static double sum(long wide, int narrow, double fraction) {
        return wide + narrow + fraction;
    }

    static String record() throws Exception {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try (ObjectOutputStream out = new ObjectOutputStream(bytes)) {
            out.writeObject(new Point(7, -8, true, "nine", new double[] {0.5}));
        }
        byte[] stream = bytes.toByteArray();
        Point read = (Point) new ObjectInputStream(new ByteArrayInputStream(stream)).readObject();
        return read.x + " " + read.y + " " + read.on + " " + read.name + " " + read.values[0]
                + " " + Point.class.getRecordComponents()[4].getAccessor().getName()
                + " " + LibraryCorners.class.getDeclaredMethod("sum", long.class, int.class, double.class)
                        .invoke(null, 5L, 2, 1.5);
    }

    static String memory() throws Exception {
        Method peek = Class.forName("libcore.io.Memory").getMethod("peekLong", long.class, boolean.class);
        try {
            return "read " + peek.invoke(null, 4096L, false);
        } catch (InvocationTargetException error) {
            return peek.getName() + " " + error.getCause();
        }
    }

    static String dictionary() throws Exception {
        byte[] dictionary = "hello world, ".getBytes();
        byte[] text = "hello world, hello again".getBytes();
        Deflater deflater = new Deflater();
        deflater.setDictionary(dictionary);
        deflater.setInput(text);
        deflater.finish();
        byte[] packed = new byte[100];
        int length = deflater.deflate(packed);
        byte[] fromZlib = {
            0x78, (byte) 0xbb, 0x23, 0x3d, 0x04, (byte) 0xa9, (byte) 0xcb, (byte) 0xc0, (byte) 0xe4,
            0x24, (byte) 0xa6, 0x27, 0x66, (byte) 0xe6, 0x01, 0x00, 0x6f, (byte) 0xc3, 0x08,
            (byte) 0xdd
        };
        return deflater.finished() + " " + (length < text.length)
                + " " + inflate(packed, length, dictionary)
                + " " + inflate(fromZlib, fromZlib.length, dictionary);
    }

    private static String inflate(byte[] packed, int length, byte[] dictionary) throws Exception {
        Inflater inflater = new Inflater();
        StringBuilder text = new StringBuilder();
        byte[] part = new byte[10];
        for (int i = 0; i < length; i++) {
            inflater.setInput(packed, i, 1);
            int count;
            while ((count = inflater.inflate(part)) > 0 || inflater.needsDictionary()) {
                text.append(new String(part, 0, count));
                if (inflater.needsDictionary()) {
                    try {
                        inflater.setDictionary(part);
                    } catch (IllegalArgumentException wrongDictionary) {
                        text.append('!');
                    }
                    inflater.setDictionary(dictionary);
                }
            }
        }
        return text + " " + inflater.finished();
    }

    static String checksum() {
        ByteBuffer bytes = ByteBuffer.allocateDirect(9);
        bytes.put("123456789".getBytes()).flip();
        CRC32 crc = new CRC32();
        crc.update(bytes);
        return Long.toHexString(crc.getValue());
    }

    static String patterns() {
        String outcome = "ab".matches("a(?=b)b") + " ";
        try {
            Pattern.compile("a[b");
        } catch (PatternSyntaxException e) {
            outcome += e.getPattern() + " " + e.getIndex();
        }
        return outcome;
    }

    static String permissions(String folder) throws IOException {
        File file = new File(folder, "guarded.txt");
        Files.write(file.toPath(), new byte[1]);
        String outcome = file.setReadOnly() + " " + file.canWrite() + " " + file.canRead();
        try {
            new FileOutputStream(file).close();
        } catch (FileNotFoundException e) {
            outcome += " refused";
        }
        outcome += " " + PosixFilePermissions.toString(Files.getPosixFilePermissions(file.toPath()));
        return outcome + " " + file.setWritable(true) + " " + file.canWrite()
                + " " + Files.getOwner(file.toPath()).getName().isEmpty();
    }

    static String links(String folder) throws IOException {
        Path target = Path.of(folder, "target.txt");
        Files.write(target, new byte[1]);
        String outcome = "";
        try {
            Files.createLink(Path.of(folder, "hard"), target);
        } catch (IOException e) {
            outcome += e.getClass().getSimpleName() + " ";
        }
        try {
            Files.createSymbolicLink(Path.of(folder, "soft"), target);
        } catch (IOException e) {
            outcome += e.getClass().getSimpleName() + " ";
        }
        int stores = 0;
        for (FileStore store : FileSystems.getDefault().getFileStores()) {
            stores++;
        }
        return outcome + stores;
    }

    static String copy(String folder) throws IOException {
        File from = new File(folder, "from.txt");
        File to = new File(folder, "to.txt");
        Files.write(from.toPath(), "text".getBytes());
        from.setLastModified(1_600_000_000_000L);
        Files.copy(from.toPath(), to.toPath(), StandardCopyOption.COPY_ATTRIBUTES);
        return Files.readAllLines(to.toPath()) + " " + to.lastModified();
    }

    static String async(String folder) throws Exception {
        Path file = Path.of(folder, "async.txt");
        try (AsynchronousFileChannel channel = AsynchronousFileChannel.open(file,
                StandardOpenOption.CREATE, StandardOpenOption.READ, StandardOpenOption.WRITE)) {
            int written = channel.write(ByteBuffer.wrap("abc".getBytes()), 0).get();
            channel.lock(0, 2, false).get();
            boolean overlaps = false;
            try {
                channel.tryLock(1, 1, false);
            } catch (OverlappingFileLockException e) {
                overlaps = true;
            }
            ByteBuffer read = ByteBuffer.allocate(5);
            CompletableFuture<Integer> count = new CompletableFuture<>();
            channel.read(read, 1, "", new CompletionHandler<Integer, String>() {
                @Override
                public void completed(Integer result, String attachment) {
                    count.complete(result);
                }

                @Override
                public void failed(Throwable error, String attachment) {
                    count.completeExceptionally(error);
                }
            });
            return written + " " + overlaps + " " + count.get()
                    + " " + new String(read.array(), 0, read.position());
        }
    }

    static String watch(String folder) throws Exception {
        Path path = Path.of(folder);
        try (var service = path.getFileSystem().newWatchService()) {
            path.register(service, StandardWatchEventKinds.ENTRY_CREATE);
            Files.write(path.resolve("new.txt"), new byte[1]);
            var key = service.poll(20, TimeUnit.SECONDS);
            return key.pollEvents().get(0).context().toString();
        }
    }

    public static void main(String[] arguments) throws Exception {
        System.out.println(record());
        System.out.println(dictionary());
        System.out.println(checksum());
        System.out.println(patterns());
        System.out.println(copy(arguments[0]));
        System.out.println(async(arguments[0]));
        System.out.println(watch(arguments[0]));
    }
}
