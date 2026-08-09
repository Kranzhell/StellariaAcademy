import { TestBed } from '@angular/core/testing';
import { OverlayContainer } from '@angular/cdk/overlay';

import { OverlayHostService } from './overlay-host.service';

describe('OverlayHostService', () => {
  let service: OverlayHostService;
  let overlayContainer: OverlayContainer;
  let container: HTMLElement;
  let host: HTMLElement;

  beforeEach(() => {
    TestBed.configureTestingModule({});
    service = TestBed.inject(OverlayHostService);
    overlayContainer = TestBed.inject(OverlayContainer);
    container = overlayContainer.getContainerElement();
    host = document.createElement('div');
    host.id = 'test-host';
    document.body.appendChild(host);
  });

  afterEach(() => {
    document.body.removeChild(host);
    service.restore();
  });

  it('moves the cdk-overlay-container into the host on attachTo', () => {
    expect(container.parentElement).toBe(document.body);
    service.attachTo(host);
    expect(container.parentElement).toBe(host);
  });

  it('returns the cdk-overlay-container to its previous parent on restore', () => {
    service.attachTo(host);
    expect(container.parentElement).toBe(host);
    service.restore();
    expect(container.parentElement).toBe(document.body);
  });

  it('restore is idempotent when called twice', () => {
    service.attachTo(host);
    service.restore();
    service.restore();
    expect(container.parentElement).toBe(document.body);
  });

  it('attachTo is a no-op when called twice with the same host', () => {
    service.attachTo(host);
    service.attachTo(host);
    expect(container.parentElement).toBe(host);
  });
});