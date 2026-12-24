import org.xml.sax.Attributes;
import org.xml.sax.SAXException;
import org.xml.sax.ext.DefaultHandler2;

public class SaxEvents extends DefaultHandler2 {
    private final StringBuilder events = new StringBuilder();

    @Override
    public void startPrefixMapping(String prefix, String uri) {
        events.append(prefix).append('=').append(uri).append(' ');
    }

    @Override
    public void startElement(String uri, String localName, String qName, Attributes attributes)
            throws SAXException {
        if (localName.equals("stop")) {
            throw new SAXException("stopped");
        }
        events.append('<').append(uri).append('|').append(localName).append('|').append(qName);
        for (int i = 0; i < attributes.getLength(); i++) {
            events.append(' ').append(attributes.getQName(i)).append('=').append(attributes.getValue(i));
        }
        events.append('>').append(attributes.getValue("id"));
    }

    @Override
    public void endElement(String uri, String localName, String qName) {
        events.append("</").append(qName).append('>');
    }

    @Override
    public void characters(char[] text, int start, int length) {
        events.append(text, start, length);
    }

    @Override
    public String toString() {
        return events.toString();
    }
}
