// AVFoundation decodes the first audio track of a local recording or video.
// Write 16 kHz mono PCM in bounded chunks. The app owns the temporary directory.
#import <AVFoundation/AVFoundation.h>
#import <CoreMedia/CoreMedia.h>
#include <stdio.h>

static int decode(NSString *input, FILE *out) {
    NSURL *url = [NSURL fileURLWithPath:input];
    AVURLAsset *asset = [AVURLAsset URLAssetWithURL:url options:nil];
    AVAssetTrack *track = [asset tracksWithMediaType:AVMediaTypeAudio].firstObject;
    if (!track) return 2;
    AVAssetReader *reader = [[AVAssetReader alloc] initWithAsset:asset error:NULL];
    NSDictionary *settings = @{AVFormatIDKey: @(kAudioFormatLinearPCM), AVSampleRateKey: @16000,
        AVNumberOfChannelsKey: @1, AVLinearPCMBitDepthKey: @16, AVLinearPCMIsFloatKey: @NO,
        AVLinearPCMIsBigEndianKey: @NO, AVLinearPCMIsNonInterleaved: @NO};
    AVAssetReaderTrackOutput *audio = [[AVAssetReaderTrackOutput alloc] initWithTrack:track outputSettings:settings];
    if (![reader canAddOutput:audio]) return 3;
    [reader addOutput:audio];
    if (![reader startReading]) return 4;
    unsigned char header[44] = "RIFF\0\0\0\0WAVEfmt \x10\0\0\0\1\0\1\0\x80\x3e\0\0\0\x7d\0\0\2\0\x10\0" "data";
    if (fwrite(header, 1, sizeof header, out) != sizeof header) return 5;
    uint32_t bytes = 0;
    while (reader.status == AVAssetReaderStatusReading) {
        @autoreleasepool {
            CMSampleBufferRef sample = [audio copyNextSampleBuffer];
            if (!sample) break;
            CMBlockBufferRef block = CMSampleBufferGetDataBuffer(sample);
            size_t size = block ? CMBlockBufferGetDataLength(block) : 0;
            if (size > UINT32_MAX - 44 - bytes) { CFRelease(sample); return 6; }
            unsigned char chunk[65536];
            for (size_t i = 0; i < size; i += sizeof chunk) {
                size_t n = MIN(size - i, sizeof chunk);
                if (CMBlockBufferCopyDataBytes(block, i, n, chunk) != kCMBlockBufferNoErr || fwrite(chunk, 1, n, out) != n) {
                    CFRelease(sample); return 7;
                }
            }
            bytes += (uint32_t)size;
            CFRelease(sample);
        }
    }
    if (!bytes || reader.status != AVAssetReaderStatusCompleted) return 8;
    uint32_t riffSize = bytes + 36;
    if (fseek(out, 4, SEEK_SET) || fwrite(&riffSize, 4, 1, out) != 1 ||
        fseek(out, 40, SEEK_SET) || fwrite(&bytes, 4, 1, out) != 1) return 9;
    return 0;
}

int main(int argc, char **argv) {
    @autoreleasepool {
        if (argc != 3) return 1;
        FILE *out = fopen(argv[2], "wbx");
        if (!out) return 1;
        int rc = decode([NSString stringWithUTF8String:argv[1]], out);
        return fclose(out) == 0 ? rc : 1;
    }
}
