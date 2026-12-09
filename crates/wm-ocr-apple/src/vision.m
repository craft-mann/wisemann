// Text recognition with Apple Vision (release 0.2.3, FR-COL-08). Local only: Vision runs on the device, no
// model download, no network. Compiled by build.rs and called from lib.rs.
//
// Every function returns 0 on success and sets *out to a malloc'd UTF-8 string (free with wm_ocr_free):
// lines in reading order, "\n" between lines of a paragraph and "\n\n" between paragraphs.
// Errors: 1 the file cannot be opened or is locked, 2 no such page, 3 recognition failed.
#import <Foundation/Foundation.h>
#import <CoreGraphics/CoreGraphics.h>
#import <ImageIO/ImageIO.h>
#import <Vision/Vision.h>
#include <stdlib.h>
#include <string.h>

// Longest side Vision gets, in pixels. A phone photo is 4000 to 12000; bigger buys nothing and costs memory.
static const int kMaxSide = 4000;

static int recognise(CGImageRef img, char **out) {
    *out = NULL;
    VNRecognizeTextRequest *req = [[VNRecognizeTextRequest alloc] init];
    req.recognitionLevel = VNRequestTextRecognitionLevelAccurate;
    // Correction would "fix" names, codes and Vietnamese words into dictionary words.
    req.usesLanguageCorrection = NO;
    req.automaticallyDetectsLanguage = YES;
    VNImageRequestHandler *handler = [[VNImageRequestHandler alloc] initWithCGImage:img options:@{}];
    NSError *err = nil;
    if (![handler performRequests:@[req] error:&err]) return 3;
    NSMutableString *text = [NSMutableString string];
    CGRect prev = CGRectNull;
    for (VNRecognizedTextObservation *o in req.results) {
        NSString *line = [[o topCandidates:1] firstObject].string;
        if (line.length == 0) continue;
        CGRect box = o.boundingBox; // normalised, origin bottom left
        if (!CGRectIsNull(prev)) {
            CGFloat gap = CGRectGetMinY(prev) - CGRectGetMaxY(box); // > 0: this line is below the previous one
            // A larger gap, or a jump back up (next column), starts a new paragraph.
            [text appendString:(gap > 0.6 * box.size.height || gap < -box.size.height) ? @"\n\n" : @"\n"];
        }
        [text appendString:line];
        prev = box;
    }
    const char *u = text.UTF8String;
    *out = strdup(u ? u : "");
    return *out ? 0 : 3;
}

int wm_ocr_image(const char *path, char **out) {
    @autoreleasepool {
        *out = NULL;
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        CGImageSourceRef src = CGImageSourceCreateWithURL((__bridge CFURLRef)url, NULL);
        if (!src) return 1;
        // The thumbnail call applies the EXIF orientation (a phone photo is often stored sideways) and caps the size.
        NSDictionary *opts = @{
            (id)kCGImageSourceCreateThumbnailFromImageAlways: @YES,
            (id)kCGImageSourceCreateThumbnailWithTransform: @YES,
            (id)kCGImageSourceThumbnailMaxPixelSize: @(kMaxSide),
        };
        CGImageRef img = CGImageSourceCreateThumbnailAtIndex(src, 0, (__bridge CFDictionaryRef)opts);
        CFRelease(src);
        if (!img) return 1;
        int rc = recognise(img, out);
        CGImageRelease(img);
        return rc;
    }
}

int wm_ocr_pdf_page(const char *path, unsigned page, char **out) {
    @autoreleasepool {
        *out = NULL;
        NSURL *url = [NSURL fileURLWithFileSystemRepresentation:path isDirectory:NO relativeToURL:nil];
        CGPDFDocumentRef doc = CGPDFDocumentCreateWithURL((__bridge CFURLRef)url);
        if (!doc) return 1;
        if (CGPDFDocumentIsEncrypted(doc) && !CGPDFDocumentIsUnlocked(doc)) { CGPDFDocumentRelease(doc); return 1; }
        CGPDFPageRef pg = (page >= 1 && page <= CGPDFDocumentGetNumberOfPages(doc)) ? CGPDFDocumentGetPage(doc, page) : NULL;
        if (!pg) { CGPDFDocumentRelease(doc); return 2; }
        CGRect box = CGPDFPageGetBoxRect(pg, kCGPDFCropBox);
        int turn = CGPDFPageGetRotationAngle(pg);
        CGFloat w = (turn == 90 || turn == 270) ? box.size.height : box.size.width;
        CGFloat h = (turn == 90 || turn == 270) ? box.size.width : box.size.height;
        if (w < 1 || h < 1) { CGPDFDocumentRelease(doc); return 3; }
        // About 200 dpi, never more than kMaxSide on the long side.
        CGFloat scale = MIN(200.0 / 72.0, kMaxSide / MAX(w, h));
        size_t pw = (size_t)ceil(w * scale), ph = (size_t)ceil(h * scale);
        CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
        CGContextRef ctx = CGBitmapContextCreate(NULL, pw, ph, 8, 0, cs, (CGBitmapInfo)kCGImageAlphaNoneSkipLast);
        CGColorSpaceRelease(cs);
        if (!ctx) { CGPDFDocumentRelease(doc); return 3; }
        CGContextSetRGBFillColor(ctx, 1, 1, 1, 1);
        CGContextFillRect(ctx, CGRectMake(0, 0, pw, ph));
        // The drawing transform fits the crop box into a rectangle but never enlarges it, so scale first and fit it
        // into the page's own size in points: the page then fills the bitmap at `scale` pixels per point.
        CGContextScaleCTM(ctx, scale, scale);
        CGContextConcatCTM(ctx, CGPDFPageGetDrawingTransform(pg, kCGPDFCropBox, CGRectMake(0, 0, w, h), 0, true));
        CGContextDrawPDFPage(ctx, pg);
        CGImageRef img = CGBitmapContextCreateImage(ctx);
        CGContextRelease(ctx);
        CGPDFDocumentRelease(doc);
        if (!img) return 3;
        int rc = recognise(img, out);
        CGImageRelease(img);
        return rc;
    }
}

void wm_ocr_free(char *s) { free(s); }
