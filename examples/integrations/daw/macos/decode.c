#include <AudioToolbox/AudioToolbox.h>
#include <CoreFoundation/CoreFoundation.h>
#include <math.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void check(OSStatus status, const char *context) {
    if (status != noErr) {
        fprintf(stderr, "%s: OSStatus %d\n", context, status);
        exit(1);
    }
}

typedef struct {
    unsigned notes;
    unsigned bends;
    unsigned metadata;
    unsigned channels;
    double first;
    double last_off;
} Summary;

static Summary inspect(MusicTrack track) {
    Summary sum = {.first = -1};
    MusicEventIterator iterator;
    check(NewMusicEventIterator(track, &iterator), "iterator");
    Boolean more;
    check(MusicEventIteratorHasCurrentEvent(iterator, &more), "get event");
    while (more) {
        MusicTimeStamp time;
        MusicEventType type;
        const void *data;
        UInt32 size;
        check(MusicEventIteratorGetEventInfo(iterator, &time, &type, &data, &size), "decode event");
        if (type == kMusicEventType_MIDINoteMessage && size == sizeof(MIDINoteMessage)) {
            const MIDINoteMessage *note = data;
            double off = time + note->duration;
            sum.notes++;
            sum.channels |= 1u << note->channel;
            if (sum.first < 0 || time < sum.first) sum.first = time;
            if (off > sum.last_off) sum.last_off = off;
        } else if (type == kMusicEventType_MIDIChannelMessage && size == sizeof(MIDIChannelMessage)) {
            const MIDIChannelMessage *message = data;
            if ((message->status & 0xf0) == 0xe0) sum.bends++;
        } else if (type == kMusicEventType_Meta) {
            sum.metadata++;
        }
        check(MusicEventIteratorNextEvent(iterator), "next event");
        check(MusicEventIteratorHasCurrentEvent(iterator, &more), "continue iteration");
    }
    check(DisposeMusicEventIterator(iterator), "dispose iterator");
    return sum;
}

int main(int argc, char **argv) {
    if (argc != 5) {
        fprintf(stderr, "usage: %s CYCLE.mid CYCLE.mpe.mid YAMAN.mid YAMAN.mpe.mid\n", argv[0]);
        return 2;
    }
    const UInt32 expected_tracks[] = {1, 1, 4, 1};
    const unsigned expected_notes[][4] = {{168}, {168}, {0, 62, 16, 16}, {94}};
    const double expected_bpm[] = {96, 96, 86, 86};
    const double expected_last_off[] = {47.883333, 47.883333, 128, 128};
    bool all_valid = true;
    for (int i = 1; i < argc; i++) {
        const char *name = argv[i];
        CFURLRef file = CFURLCreateFromFileSystemRepresentation(NULL, (const UInt8 *)name, strlen(name), false);
        if (!file) return 1;
        MusicSequence sequence;
        check(NewMusicSequence(&sequence), "create sequence");
        check(MusicSequenceFileLoad(sequence, file, kMusicSequenceFile_MIDIType, 0), "load MIDI");
        CFRelease(file);
        UInt32 count;
        check(MusicSequenceGetTrackCount(sequence, &count), "count tracks");
        MusicTimeStamp seconds, beat;
        check(MusicSequenceGetSecondsForBeats(sequence, 1, &seconds), "decode tempo");
        check(MusicSequenceGetBeatsForSeconds(sequence, seconds, &beat), "tempo round trip");
        const double bpm = 60.0 / seconds;
        bool valid = count == expected_tracks[i - 1] && fabs(bpm - expected_bpm[i - 1]) < 0.001
            && fabs(beat - 1) < 0.0001;
        double last_off = 0;
        unsigned bends = 0;
        printf("%s musical_tracks=%u first_bpm=%.6f\n", name, count, bpm);
        for (UInt32 j = 0; j < count; j++) {
            MusicTrack track;
            check(MusicSequenceGetIndTrack(sequence, j, &track), "get track");
            Summary sum = inspect(track);
            valid = valid && sum.notes == expected_notes[i - 1][j];
            if (sum.last_off > last_off) last_off = sum.last_off;
            bends += sum.bends;
            printf("  track=%u paired_notes=%u bends=%u meta=%u channel_mask=0x%x first_beat=%.6f last_note_off=%.6f\n",
                   j, sum.notes, sum.bends, sum.metadata, sum.channels, sum.first, sum.last_off);
        }
        check(DisposeMusicSequence(sequence), "dispose sequence");
        const bool mpe = (i % 2) == 0;
        valid = valid && fabs(last_off - expected_last_off[i - 1]) < 0.001 && (mpe ? bends > 0 : bends == 0);
        if (!valid) fprintf(stderr, "Unexpected track, note, bend, or tempo data in %s.\n", name);
        all_valid = all_valid && valid;
    }
    return all_valid ? 0 : 1;
}
